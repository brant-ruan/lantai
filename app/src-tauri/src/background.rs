//! Cooperative cancellation for read-only background requests. Generation jobs
//! have independent lifetimes and are never cancelled by a view change.

use crate::state::AppState;
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

#[derive(Default)]
pub struct Background(Mutex<HashMap<String, Arc<AtomicBool>>>);

pub struct Request<'a> {
    jobs: &'a Background,
    id: String,
    cancelled: Arc<AtomicBool>,
}

impl Background {
    pub fn start(&self, id: String) -> Request<'_> {
        let cancelled = Arc::new(AtomicBool::new(false));
        self.0.lock().unwrap().insert(id.clone(), cancelled.clone());
        Request {
            jobs: self,
            id,
            cancelled,
        }
    }

    fn cancel(&self, id: &str) {
        if let Some(flag) = self.0.lock().unwrap().get(id) {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

impl Request<'_> {
    pub fn flag(&self) -> Arc<AtomicBool> {
        self.cancelled.clone()
    }
}

impl Drop for Request<'_> {
    fn drop(&mut self) {
        self.jobs.0.lock().unwrap().remove(&self.id);
    }
}

#[tauri::command]
pub fn cancel_background(state: tauri::State<'_, AppState>, request_id: String) {
    state.background.cancel(&request_id);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancelling_one_read_leaves_others_running_and_releases_flags() {
        let jobs = Background::default();
        let first = jobs.start("first".into());
        let second = jobs.start("second".into());
        jobs.cancel("first");
        assert!(first.flag().load(Ordering::Relaxed));
        assert!(!second.flag().load(Ordering::Relaxed));
        drop((first, second));
        jobs.cancel("first");
        assert!(jobs.0.lock().unwrap().is_empty());
    }
}
