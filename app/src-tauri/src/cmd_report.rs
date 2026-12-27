//! Daily, weekly, monthly and quarterly report commands: state and estimates, background generation,
//! versions and status, project roll-ups and Markdown export.
//!
//! What is sent to the front end is in `report_dto`; running jobs (one per period, each
//! cancellable) is in `report_jobs`.

use std::path::PathBuf;

use aj_report::export::{default_export_path, export_markdown, AnchorExportMode, ExportTarget};
use aj_report::layered::LayeredEstimate;
use aj_report::material::MaterialContext;
use aj_report::period::{Month, Quarter, Week};
use aj_report::progress::Progress;
use aj_report::prompt_library::{KIND_DAILY, KIND_MONTHLY, KIND_QUARTERLY, KIND_WEEKLY};
use aj_report::AppConfig;
use aj_report::{
    daily::estimate_daily,
    generate_daily,
    material::pending_digests,
    monthly::{estimate_monthly, generate_monthly},
    quarterly::{estimate_quarterly, generate_quarterly},
    rollup::{project_rollup, Granularity},
    stage1::{digest_single_slice, SliceRequest},
    versions,
    weekly::{estimate_weekly, generate_weekly},
    Engine, ReportMode, ReportOptions, StoredDigest, DEFAULT_CONCURRENCY,
};
use aj_store::{ReportStatus, Store};
use anyhow::Context;
use chrono::{Local, Utc};

use crate::error::{CmdError, CmdResult};
use crate::report_dto::{
    report_state, DailyResultDto, ExportResultDto, PeriodResultDto, PreDigestCandidateDto,
    ProjectRollupDto, ProjectRollupEntryDto, ReportEstimateDto, ReportStateDto,
};
use crate::report_jobs;
use crate::state::AppState;

/// Opens the store and config and builds the context estimates share, for the model `engine`.
fn with_estimate_context<T>(
    state: &AppState,
    engine: Option<&str>,
    f: impl FnOnce(&Store, &AppConfig, &MaterialContext) -> CmdResult<T>,
) -> CmdResult<T> {
    let store = state.open_store()?;
    let cfg = state.load_config()?;
    let engine_name = cfg
        .estimate_engine(engine, &state.data_dir.join("runner"))?
        .name();
    let budgets = cfg.budgets();
    let ctx = MaterialContext {
        engine_name: &engine_name,
        budgets: &budgets,
        now: Utc::now(),
        language: state.report_language(&[])?,
    };
    f(&store, &cfg, &ctx)
}

#[tauri::command(async)]
pub fn get_daily_report_state(
    state: tauri::State<'_, AppState>,
    date: String,
    engine: Option<String>,
) -> CmdResult<ReportStateDto> {
    with_estimate_context(&state, engine.as_deref(), |store, cfg, ctx| {
        let est = estimate_daily(store, &Local, &date, None, ctx)?;
        report_state(
            store,
            cfg,
            KIND_DAILY,
            &date,
            ctx.language,
            est.into(),
            &default_export_path(&state.export_dir, ExportTarget::Report(KIND_DAILY), &date),
        )
    })
}

/// The slices of `date` that background pre-digest may digest with the model `engine`.
#[tauri::command(async)]
pub fn predigest_candidates(
    state: tauri::State<'_, AppState>,
    date: String,
    engine: Option<String>,
) -> CmdResult<Vec<PreDigestCandidateDto>> {
    with_estimate_context(&state, engine.as_deref(), |store, _, ctx| {
        Ok(pending_digests(store, &Local, &date, ctx)?
            .into_iter()
            .map(|m| PreDigestCandidateDto {
                slice_id: m.slice.id,
                agent: m.session.agent.as_str().to_string(),
                ended_at: m.slice.slice_end_at.to_rfc3339(),
            })
            .collect())
    })
}

/// The weekly report of an ISO week (`2026-W47`): estimate, staleness and versions.
#[tauri::command(async)]
pub fn get_weekly_report_state(
    state: tauri::State<'_, AppState>,
    week: String,
    engine: Option<String>,
) -> CmdResult<ReportStateDto> {
    let week = Week::parse(&week)?;
    with_estimate_context(&state, engine.as_deref(), |store, cfg, ctx| {
        let est = estimate_weekly(store, &Local, week, None, ctx)?;
        let key = week.key();
        report_state(
            store,
            cfg,
            KIND_WEEKLY,
            &key,
            ctx.language,
            ReportEstimateDto {
                slices_used: est.slices_used,
                slices_ignored: est.slices_ignored,
                digests_cached: est.digests_cached,
                digests_pending: est.digests_pending,
                digests_other_model: est.digests_other_model,
                digests_reused_other_model: est.digests_reused_other_model,
                // Weekly material size depends on per-day condensing; not estimated.
                estimated_chars: 0,
                staleness: est.staleness.map(Into::into),
                unreported_parts: Vec::new(),
            },
            &default_export_path(&state.export_dir, ExportTarget::Report(KIND_WEEKLY), &key),
        )
    })
}

/// The monthly report of a calendar month (`2026-11`): weekly coverage, staleness and versions.
#[tauri::command(async)]
pub fn get_monthly_report_state(
    state: tauri::State<'_, AppState>,
    month: String,
    engine: Option<String>,
) -> CmdResult<ReportStateDto> {
    let month = Month::parse(&month)?;
    with_estimate_context(&state, engine.as_deref(), |store, cfg, ctx| {
        let est = estimate_monthly(store, &Local, month, None, ctx)?;
        let key = month.key();
        report_state(
            store,
            cfg,
            KIND_MONTHLY,
            &key,
            ctx.language,
            layered_estimate(est),
            &default_export_path(&state.export_dir, ExportTarget::Report(KIND_MONTHLY), &key),
        )
    })
}

/// The quarterly report of a quarter (`2026-Q4`): monthly coverage, staleness and versions.
#[tauri::command(async)]
pub fn get_quarterly_report_state(
    state: tauri::State<'_, AppState>,
    quarter: String,
    engine: Option<String>,
) -> CmdResult<ReportStateDto> {
    let quarter = Quarter::parse(&quarter)?;
    with_estimate_context(&state, engine.as_deref(), |store, cfg, ctx| {
        let est = estimate_quarterly(store, &Local, quarter, None, ctx)?;
        let key = quarter.key();
        report_state(
            store,
            cfg,
            KIND_QUARTERLY,
            &key,
            ctx.language,
            layered_estimate(est),
            &default_export_path(
                &state.export_dir,
                ExportTarget::Report(KIND_QUARTERLY),
                &key,
            ),
        )
    })
}

/// A report written from the level below: its parts' reports stand in for digests.
fn layered_estimate(est: LayeredEstimate) -> ReportEstimateDto {
    ReportEstimateDto {
        slices_used: est.slices_used,
        slices_ignored: est.slices_ignored,
        digests_cached: est.parts_reported,
        digests_pending: est.unreported_parts.len(),
        digests_other_model: 0,
        digests_reused_other_model: 0,
        estimated_chars: est.estimated_chars,
        staleness: est.staleness.map(Into::into),
        unreported_parts: est.unreported_parts,
    }
}

/// A project's progress taken from its sections in the daily or weekly reports.
#[tauri::command(async)]
pub fn get_project_rollup(
    state: tauri::State<'_, AppState>,
    project_id: i64,
    period_key: String,
    granularity: String,
    since_date: Option<String>,
    until_date: Option<String>,
) -> CmdResult<ProjectRollupDto> {
    let store = state.open_store()?;
    let granularity = Granularity::parse(&granularity)?;
    let project = store
        .project(project_id)?
        .with_context(|| format!("no project with ID {project_id}"))?;
    let rollup = project_rollup(
        &store,
        project_id,
        &project.name,
        granularity,
        since_date.as_deref(),
        until_date.as_deref(),
        &period_key,
    )?;
    let default_export_path = default_export_path(
        &state.export_dir,
        ExportTarget::Project(&project.name),
        &period_key,
    )
    .to_string_lossy()
    .into_owned();

    Ok(ProjectRollupDto {
        project_id,
        project_name: project.name,
        period_key,
        granularity: granularity.report_kind().to_string(),
        entries: rollup
            .entries
            .into_iter()
            .map(|e| ProjectRollupEntryDto {
                period: e.period_key,
                label: e.label,
                status: status_text(e.status),
                markdown: e.markdown,
                updated_at: e.updated_at,
            })
            .collect(),
        unreported_periods: rollup.unreported,
        combined_markdown: rollup.combined_markdown,
        default_export_path,
    })
}

#[tauri::command]
pub async fn digest_slice_now(
    state: tauri::State<'_, AppState>,
    slice_id: i64,
    engine: Option<String>,
    force: bool,
) -> CmdResult<StoredDigest> {
    let cfg = state.load_config()?;
    let language = state.report_language(&[])?;
    let data_dir = state.data_dir.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let built_engine = cfg.build_engine(engine.as_deref(), &data_dir.join("runner"))?;
        let budgets = cfg.budgets();
        let mut store = Store::open(&data_dir.join(crate::state::DB_FILE))?;
        digest_single_slice(
            &mut store,
            built_engine.as_ref(),
            &Local,
            slice_id,
            SliceRequest {
                budgets: &budgets,
                now: Utc::now(),
                language,
                force,
            },
        )
        .map_err(CmdError::from)
    })
    .await
    .map_err(|e| format!("slice digest task failed: {e}"))?
}

/// A report's status as the front end shows it; empty for a period with only notes.
pub(crate) fn status_text(status: Option<ReportStatus>) -> String {
    status.map(|s| s.to_string()).unwrap_or_default()
}

/// What the front end asks for when generating a report of any kind.
struct GenerateRequest<P> {
    period: P,
    prompt: Option<String>,
    engine: Option<String>,
    update: Option<bool>,
}

/// The signature `generate_daily`, `generate_weekly`, `generate_monthly` and
/// `generate_quarterly` share.
type GenerateFn<P, R> = fn(
    &mut Store,
    &dyn Engine,
    &Local,
    &ReportOptions<P>,
    &mut dyn FnMut(&Progress),
) -> anyhow::Result<R>;

/// Generates a report as job `key`: builds the engine and options from the request and the
/// config, runs `generate` on the job's thread and converts its result for the front end.
async fn run_generation<P, R, T>(
    window: tauri::Window,
    state: &AppState,
    key: String,
    req: GenerateRequest<P>,
    generate: GenerateFn<P, R>,
) -> CmdResult<T>
where
    P: Send + 'static,
    R: 'static,
    T: From<R> + Send + 'static,
{
    let cfg = state.load_config()?;
    let language = state.report_language(&[])?;
    let data_dir = state.data_dir.clone();
    report_jobs::run(window, state, key, move |cancel, progress| {
        let engine = cfg.build_engine(req.engine.as_deref(), &data_dir.join("runner"))?;
        let mut store = Store::open(&data_dir.join(crate::state::DB_FILE))?;
        let opts = ReportOptions {
            language,
            period: req.period,
            project: None,
            prompt: req.prompt,
            concurrency: DEFAULT_CONCURRENCY,
            dry_run: false,
            budgets: cfg.budgets(),
            cancel: Some(cancel),
            mode: ReportMode::from_update(req.update.unwrap_or(false)),
            now: Utc::now(),
        };
        let r = generate(&mut store, engine.as_ref(), &Local, &opts, progress)?;
        Ok(T::from(r))
    })
    .await
}

/// Generates the daily report of a date (`2026-11-20`); the job key is the date.
#[tauri::command]
pub async fn generate_daily_report(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    date: String,
    prompt: Option<String>,
    engine: Option<String>,
    update: Option<bool>,
) -> CmdResult<DailyResultDto> {
    let req = GenerateRequest {
        period: date.clone(),
        prompt,
        engine,
        update,
    };
    run_generation(window, &state, date, req, generate_daily).await
}

/// Generates the weekly report of an ISO week (`2026-W47`); the job key is the week key.
#[tauri::command]
pub async fn generate_weekly_report(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    week: String,
    prompt: Option<String>,
    engine: Option<String>,
    update: Option<bool>,
) -> CmdResult<PeriodResultDto> {
    let week = Week::parse(&week)?;
    let req = GenerateRequest {
        period: week,
        prompt,
        engine,
        update,
    };
    run_generation(window, &state, week.key(), req, generate_weekly).await
}

/// Generates the monthly report of a calendar month (`2026-11`); the job key is the month key.
#[tauri::command]
pub async fn generate_monthly_report(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    month: String,
    prompt: Option<String>,
    engine: Option<String>,
    update: Option<bool>,
) -> CmdResult<PeriodResultDto> {
    let month = Month::parse(&month)?;
    let req = GenerateRequest {
        period: month,
        prompt,
        engine,
        update,
    };
    run_generation(window, &state, month.key(), req, generate_monthly).await
}

/// Generates the quarterly report of a quarter (`2026-Q4`); the job key is the quarter key.
#[tauri::command]
pub async fn generate_quarterly_report(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    quarter: String,
    prompt: Option<String>,
    engine: Option<String>,
    update: Option<bool>,
) -> CmdResult<PeriodResultDto> {
    let quarter = Quarter::parse(&quarter)?;
    let req = GenerateRequest {
        period: quarter,
        prompt,
        engine,
        update,
    };
    run_generation(window, &state, quarter.key(), req, generate_quarterly).await
}

/// Requests cancellation of the job for a period (a date, week, month or quarter key); a no-op when
/// nothing is running.
#[tauri::command(async)]
pub fn cancel_report_generation(state: tauri::State<'_, AppState>, period: String) {
    report_jobs::cancel(&state, &period);
}

/// Keys of the report jobs currently running.
#[tauri::command(async)]
pub fn running_report_jobs(state: tauri::State<'_, AppState>) -> Vec<String> {
    report_jobs::running(&state)
}

#[tauri::command(async)]
pub fn save_report_edit(
    state: tauri::State<'_, AppState>,
    report_type: String,
    period_key: String,
    project_id: Option<i64>,
    markdown: String,
) -> CmdResult<i64> {
    let mut store = state.open_store()?;
    let language = state.report_language(&[])?;
    versions::save_user_edit(
        &mut store,
        &report_type,
        &period_key,
        project_id,
        &markdown,
        language,
    )
    .map_err(CmdError::from)
}

#[tauri::command(async)]
pub fn set_report_status(
    state: tauri::State<'_, AppState>,
    report_type: String,
    period_key: String,
    project_id: Option<i64>,
    status: String,
) -> CmdResult<bool> {
    let store = state.open_store()?;
    let status = ReportStatus::parse_or_err(&status)?;
    store
        .set_report_status(&report_type, &period_key, project_id, status)
        .map_err(CmdError::from)
}

#[tauri::command(async)]
pub fn restore_report_version(
    state: tauri::State<'_, AppState>,
    report_type: String,
    period_key: String,
    project_id: Option<i64>,
    version_id: i64,
) -> CmdResult<bool> {
    let store = state.open_store()?;
    store
        .set_current_report_version(&report_type, &period_key, project_id, version_id)
        .map_err(CmdError::from)
}

/// Exports a report, or a project page's roll-up (`report_type` `project`), as Markdown.
#[allow(clippy::too_many_arguments)]
#[tauri::command(async)]
pub fn export_report(
    state: tauri::State<'_, AppState>,
    report_type: String,
    period_key: String,
    project_name: Option<String>,
    markdown: String,
    custom_path: Option<String>,
    anchor_mode: String,
    force: bool,
) -> CmdResult<ExportResultDto> {
    let mode = AnchorExportMode::parse(&anchor_mode)?;
    let target = match custom_path
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
    {
        Some(p) => PathBuf::from(p),
        None => {
            let target = match report_type.as_str() {
                "project" => ExportTarget::Project(project_name.as_deref().unwrap_or("project")),
                kind => ExportTarget::Report(kind),
            };
            default_export_path(&state.export_dir, target, &period_key)
        }
    };
    Ok(export_markdown(&state.data_dir, &target, &markdown, mode, force)?.into())
}

#[tauri::command]
pub async fn pick_export_directory(default_dir: Option<String>) -> CmdResult<Option<String>> {
    let start = default_dir.map(|raw| PathBuf::from(raw.trim()));
    let picked = crate::pickers::choose_folder("Select Export Folder".to_string(), start).await?;
    Ok(picked.map(|p| p.to_string_lossy().into_owned()))
}
