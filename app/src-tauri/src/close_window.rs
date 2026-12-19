//! macOS close-to-hide. Ordering a full-screen window out leaves an empty black Space.
//! Wait for AppKit to finish leaving that Space before hiding the main window.

use std::cell::RefCell;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2_app_kit::NSWindowDidExitFullScreenNotification;
use objc2_foundation::{NSNotificationCenter, NSNotificationName};
use tauri::{Runtime, Window};

struct PendingClose {
    observer: Retained<ProtocolObject<dyn NSObjectProtocol>>,
    hide: bool,
}

// There is one main window. Keep the AppKit observer token on its event thread.
thread_local! {
    static PENDING: RefCell<Option<PendingClose>> = const { RefCell::new(None) };
}

pub fn reopen() {
    update_pending(false);
}

fn update_pending(hide: bool) -> bool {
    PENDING.with_borrow_mut(|current| {
        let Some(pending) = current else {
            return false;
        };
        pending.hide = hide;
        true
    })
}

pub fn hide_when_windowed<R: Runtime>(window: &Window<R>) -> tauri::Result<()> {
    // Tao can already report windowed while the exit animation is still in progress.
    if update_pending(true) {
        return Ok(());
    }
    if !window.is_fullscreen()? {
        return window.hide();
    }

    // SAFETY: Tauri delivers CloseRequested on the main thread and the window is alive
    // throughout this handler. AppKit filters notifications by this NSWindow's identity.
    let native = unsafe { &*window.ns_window()?.cast::<AnyObject>() };
    let main = window.clone();
    // SAFETY: this AppKit constant is available on every supported macOS version.
    let did_exit = unsafe { NSWindowDidExitFullScreenNotification };
    defer_hide(native, did_exit, move || {
        if let Err(error) = main.hide() {
            eprintln!("Could not hide the main window: {error}");
        }
    });
    window.set_fullscreen(false).inspect_err(|_| {
        remove_observer();
    })
}

fn defer_hide(
    window: &AnyObject,
    until: &NSNotificationName,
    hide: impl Fn() + Send + Sync + 'static,
) {
    let handler = RcBlock::new(move |_| {
        if remove_observer() {
            hide();
        }
    });
    // SAFETY: the block is sendable. With no queue it runs on the posting thread,
    // which for this NSWindow notification is the main thread.
    let observer = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(until),
            Some(window),
            None,
            &handler,
        )
    };
    PENDING.set(Some(PendingClose {
        observer,
        hide: true,
    }));
}

fn remove_observer() -> bool {
    let Some(pending) = PENDING.take() else {
        return false;
    };
    // SAFETY: this is the token returned by the same notification center above.
    unsafe { NSNotificationCenter::defaultCenter().removeObserver((*pending.observer).as_ref()) };
    pending.hide
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_foundation::{ns_string, NSObject};
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    #[test]
    fn only_the_requested_window_can_finish_a_pending_close() {
        let window = NSObject::new();
        let other = NSObject::new();
        let name = ns_string!("LantaiTestDidExitFullScreen");
        let hides = Arc::new(AtomicUsize::new(0));
        let close = || {
            let hides = hides.clone();
            defer_hide(&window, name, move || {
                hides.fetch_add(1, Ordering::Relaxed);
            });
        };
        // SAFETY: this private notification accepts any NSObject as its sender.
        let finish = |sender: &NSObject| unsafe {
            NSNotificationCenter::defaultCenter().postNotificationName_object(name, Some(sender));
        };

        close();
        finish(&other);
        assert_eq!(hides.load(Ordering::Relaxed), 0);
        assert!(update_pending(true));
        finish(&window);
        assert!(!update_pending(true));
        finish(&window);
        assert_eq!(hides.load(Ordering::Relaxed), 1);

        close();
        reopen();
        finish(&window);
        assert_eq!(hides.load(Ordering::Relaxed), 1);
        assert!(!update_pending(true));
    }
}
