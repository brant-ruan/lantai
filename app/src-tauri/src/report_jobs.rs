//! Report generation jobs: one per report scope (a date, week or month key), each with its own
//! cancel flag, run on their own thread with progress events tagged by the key.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use aj_report::progress::Progress;
use serde::Serialize;
use tauri::Emitter;

use crate::error::{CmdError, CmdResult};
use crate::state::AppState;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportProgressDto {
    pub key: String,
    pub progress: Progress,
}

/// Registers a job and returns its cancel flag; fails if the same scope is already running.
fn start_job(state: &AppState, key: &str) -> CmdResult<Arc<AtomicBool>> {
    let mut jobs = state
        .report_jobs
        .lock()
        .map_err(|_| "internal lock error")?;
    if jobs.contains_key(key) {
        return Err(format!("a report for {key} is already being generated").into());
    }
    let flag = Arc::new(AtomicBool::new(false));
    jobs.insert(key.to_string(), flag.clone());
    Ok(flag)
}

fn finish_job(state: &AppState, key: &str) {
    if let Ok(mut jobs) = state.report_jobs.lock() {
        jobs.remove(key);
    }
}

/// Asks the job `key` to stop; a no-op when nothing is running for it.
pub fn cancel(state: &AppState, key: &str) {
    if let Ok(jobs) = state.report_jobs.lock() {
        if let Some(flag) = jobs.get(key) {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

/// Keys of the jobs currently running.
pub fn running(state: &AppState) -> Vec<String> {
    state
        .report_jobs
        .lock()
        .map(|jobs| jobs.keys().cloned().collect())
        .unwrap_or_default()
}

/// Runs one report job on its own thread, streaming progress events tagged with `key`.
///
/// A cancel returns at once, even while a model call is in flight; the abandoned run
/// stops at its next check and saves nothing.
pub async fn run<T, F>(
    window: tauri::Window,
    state: &AppState,
    key: String,
    work: F,
) -> CmdResult<T>
where
    T: Send + 'static,
    F: FnOnce(Arc<AtomicBool>, &mut dyn FnMut(&Progress)) -> CmdResult<T> + Send + 'static,
{
    let cancel_flag = start_job(state, &key)?;
    let progress_key = key.clone();
    let progress_flag = cancel_flag.clone();
    let worker_flag = cancel_flag.clone();
    let progress_window = window.clone();
    let (tx, rx) = std::sync::mpsc::channel::<CmdResult<T>>();
    std::thread::spawn(move || {
        let mut progress = |p: &Progress| {
            eprintln!("[report {progress_key}] {p}");
            // Once cancelled, the job is gone from the UI; stay quiet.
            if progress_flag.load(Ordering::Relaxed) {
                return;
            }
            let _ = progress_window.emit(
                "report-progress",
                ReportProgressDto {
                    key: progress_key.clone(),
                    progress: p.clone(),
                },
            );
        };
        let _ = tx.send(work(worker_flag, &mut progress));
    });
    let res = tauri::async_runtime::spawn_blocking(move || loop {
        match rx.recv_timeout(std::time::Duration::from_millis(200)) {
            Ok(r) => return r,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if cancel_flag.load(Ordering::Relaxed) {
                    return Err("report generation was cancelled".into());
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                return Err("report task stopped unexpectedly".into())
            }
        }
    })
    .await
    .map_err(|e| CmdError::from(format!("report task failed: {e}")))
    .and_then(|r| r);

    finish_job(state, &key);
    let _ = window.emit("report-job-finished", key);
    res
}
