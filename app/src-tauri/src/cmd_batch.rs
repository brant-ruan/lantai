//! Sidebar batch commands for planning report work and setting report status.

use aj_report::{batch, rollup::Granularity};
use aj_store::{ReportStatus, Store};
use chrono::Local;
use serde::Serialize;

use crate::error::CmdResult;
use crate::state::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchItemDto {
    pub period_key: String,
    pub has_inputs: bool,
    pub missing_parts: Vec<String>,
    pub status: String,
    pub stale: bool,
    pub action: String,
    pub can_regenerate: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchPlanDto {
    pub items: Vec<BatchItemDto>,
    pub missing_count: usize,
    pub stale_count: usize,
    pub regenerate_count: usize,
    pub batch_concurrency: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchStatusResultDto {
    pub updated: Vec<String>,
    pub skipped: Vec<String>,
}

#[tauri::command]
pub async fn plan_batch(
    state: tauri::State<'_, AppState>,
    report_type: String,
    period_keys: Vec<String>,
    include_final: bool,
    request_id: Option<String>,
) -> CmdResult<BatchPlanDto> {
    // Only previews have request IDs. A run must always re-plan from scratch.
    let request = request_id.map(|id| state.background.start(id));
    let cancel = request.as_ref().map(|r| r.flag());
    let cache = request.as_ref().map(|_| state.input_cache.clone());
    let cfg = state.load_config()?;
    let data_dir = state.data_dir.clone();
    let granularity = Granularity::parse(&report_type)?;
    let language = state.report_language(&[])?;
    tauri::async_runtime::spawn_blocking(move || {
        let store = Store::open(&data_dir.join(crate::state::DB_FILE))?;
        let budgets = cfg.budgets();
        let planner = batch::Planner {
            cache: cache.as_deref(),
            cancelled: &|| {
                cancel
                    .as_ref()
                    .is_some_and(|flag| flag.load(std::sync::atomic::Ordering::Relaxed))
            },
        };
        let plan = planner.plan_batch(
            &store,
            &Local,
            granularity,
            &period_keys,
            include_final,
            &budgets,
            language,
        )?;
        Ok(BatchPlanDto {
            items: plan
                .items
                .into_iter()
                .map(|item| BatchItemDto {
                    period_key: item.period_key,
                    has_inputs: item.has_inputs,
                    missing_parts: item.missing_parts,
                    status: item.status.as_str().to_string(),
                    stale: item.stale,
                    action: item.action.as_str().to_string(),
                    can_regenerate: item.can_regenerate,
                })
                .collect(),
            missing_count: plan.missing_count,
            stale_count: plan.stale_count,
            regenerate_count: plan.regenerate_count,
            batch_concurrency: plan.batch_concurrency,
        })
    })
    .await
    .map_err(|e| format!("batch plan task failed: {e}"))?
}

#[tauri::command(async)]
pub fn set_reports_status(
    state: tauri::State<'_, AppState>,
    report_type: String,
    period_keys: Vec<String>,
    status: String,
) -> CmdResult<BatchStatusResultDto> {
    let kind = Granularity::parse(&report_type)?.report_kind();
    let mut store = state.open_store()?;
    let status = ReportStatus::parse_or_err(&status)?;
    let res = store.set_reports_status(kind, &period_keys, None, status)?;
    Ok(BatchStatusResultDto {
        updated: res.updated,
        skipped: res.skipped,
    })
}
