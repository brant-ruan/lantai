//! A PNG of part of the app's web view, taken by the web view itself (`WKWebView` on macOS), so
//! it is exactly what is on screen. WebKit paints it afresh at [`MIN_SCALE`] pixels per CSS
//! pixel or the screen's density, whichever is higher, so it stays sharp on a 1x display.
//! Saving a year in review card as an image uses it.

use serde::Deserialize;

use crate::error::CmdResult;

/// A rectangle of the web view in CSS pixels, which are its points at page zoom 1.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The fewest image pixels per CSS pixel, whatever the screen.
const MIN_SCALE: f64 = 2.0;

/// How long to wait for the web view to deliver the snapshot.
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// The PNG of `rect` of `webview`. Blocks until the snapshot arrives: call it off the main
/// thread, which takes it.
#[cfg(target_os = "macos")]
pub fn png(webview: &tauri::Webview, rect: Rect) -> CmdResult<Vec<u8>> {
    // WebKit multiplies the snapshot width (in points) by the screen's density; asking for a
    // wider snapshot makes it paint the page larger, not stretch the screen's pixels.
    let density = webview.window().scale_factor().unwrap_or(1.0).max(1.0);
    let width = rect.width * MIN_SCALE.max(density) / density;
    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSImage;
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use objc2_foundation::{NSError, NSNumber};
    use objc2_web_kit::{WKSnapshotConfiguration, WKWebView};

    let (tx, rx) = std::sync::mpsc::channel::<Result<Vec<u8>, String>>();
    webview
        .with_webview(move |platform| {
            let Some(mtm) = MainThreadMarker::new() else {
                let _ = tx.send(Err("the snapshot must start on the main thread".into()));
                return;
            };
            // SAFETY: on macOS the platform web view is the window's `WKWebView`, alive for
            // the duration of this callback, which runs on the main thread.
            let view: &WKWebView = unsafe { &*platform.inner().cast::<WKWebView>() };
            let config = unsafe { WKSnapshotConfiguration::new(mtm) };
            let frame = CGRect::new(
                CGPoint::new(rect.x, rect.y),
                CGSize::new(rect.width, rect.height),
            );
            unsafe {
                config.setRect(frame);
                config.setSnapshotWidth(Some(&NSNumber::new_f64(width)));
            }
            let handler = RcBlock::new(move |image: *mut NSImage, error: *mut NSError| {
                // SAFETY: WebKit passes either a valid image or a valid error.
                let result = match unsafe { image.as_ref() } {
                    Some(image) => encode(image),
                    None => Err(unsafe { error.as_ref() }
                        .map(|e| e.localizedDescription().to_string())
                        .unwrap_or_else(|| "the web view returned no image".into())),
                };
                let _ = tx.send(result);
            });
            unsafe {
                view.takeSnapshotWithConfiguration_completionHandler(Some(&config), &handler)
            };
        })
        .map_err(|e| format!("cannot reach the web view: {e}"))?;
    rx.recv_timeout(TIMEOUT)
        .map_err(|_| "the snapshot did not arrive".to_string())?
        .map_err(Into::into)
}

#[cfg(target_os = "macos")]
fn encode(image: &objc2_app_kit::NSImage) -> Result<Vec<u8>, String> {
    use objc2::runtime::AnyObject;
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep};
    use objc2_foundation::{NSDictionary, NSString};

    let tiff = image
        .TIFFRepresentation()
        .ok_or("the snapshot has no bitmap")?;
    let bitmap = NSBitmapImageRep::imageRepWithData(&tiff).ok_or("the snapshot cannot be read")?;
    let properties = NSDictionary::<NSString, AnyObject>::new();
    // SAFETY: an empty property dictionary is valid for every file type.
    let png = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &properties)
    }
    .ok_or("the snapshot cannot be written as PNG")?;
    Ok(png.to_vec())
}

#[cfg(not(target_os = "macos"))]
pub fn png(_webview: &tauri::Webview, _rect: Rect) -> CmdResult<Vec<u8>> {
    Err("saving an image of the page needs macOS".into())
}
