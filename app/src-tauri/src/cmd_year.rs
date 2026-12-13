//! Year in review commands: the years offered and the year in numbers
//! (`aj_core::stats::load_year_stats`), sent as DTOs, and saving a card as an image.

use aj_core::slice::local_date;
use aj_core::stats::{default_year, load_year_stats, years_offered, YearStats};
use chrono::{Local, Utc};
use serde::Serialize;

use crate::cmd_stats::{StatsAgentItemDto, StatsToolCategoryDto, TokenStatsDto};
use crate::error::CmdResult;
use crate::pickers;
use crate::snapshot::{self, Rect};
use crate::state::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YearsDto {
    /// Years with activity, oldest first.
    pub years: Vec<i32>,
    /// The year the page opens on.
    pub default_year: i32,
    /// Each year's review status, in the order of `years`.
    pub narratives: Vec<aj_report::yearly::ReviewStatus>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YearDayDto {
    pub date: String,
    pub active_minutes: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YearRunDto {
    pub days: u64,
    pub start: String,
    pub end: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YearTopProjectDto {
    pub project_id: i64,
    pub name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YearMonthDto {
    pub month: u32,
    pub active_minutes: i64,
    pub top_minutes: Vec<i64>,
    pub other_minutes: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YearProjectDto {
    pub project_id: i64,
    pub name: String,
    pub active_minutes: i64,
    pub share_pct: f64,
    pub active_days: u64,
    pub sessions: u64,
    pub lines_added: u64,
    pub lines_removed: u64,
    pub first_date: String,
    pub last_date: String,
    pub months: Vec<u32>,
    pub month_minutes: Vec<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YearStatsDto {
    pub year: i32,
    pub data_since: Option<String>,
    pub as_of: Option<String>,
    pub active_minutes: i64,
    pub active_days: u64,
    pub sessions: u64,
    pub turns: u64,
    pub files_changed: u64,
    pub lines_added: u64,
    pub lines_removed: u64,
    pub projects_active: u64,
    pub projects_created: u64,
    pub days: Vec<YearDayDto>,
    pub longest_run: Option<YearRunDto>,
    pub busiest_day: Option<YearDayDto>,
    pub hours: Vec<i64>,
    pub peak_hour: Option<u8>,
    pub late_night_pct: f64,
    pub weekdays: Vec<i64>,
    pub top_projects: Vec<YearTopProjectDto>,
    pub months: Vec<YearMonthDto>,
    pub projects: Vec<YearProjectDto>,
    pub agents: Vec<StatsAgentItemDto>,
    pub total_tool_calls: u64,
    pub tools: Vec<StatsToolCategoryDto>,
    pub tokens: TokenStatsDto,
    pub models_used: u64,
}

impl From<YearStats> for YearStatsDto {
    fn from(y: YearStats) -> Self {
        let day = |(date, active_minutes): (chrono::NaiveDate, i64)| YearDayDto {
            date: date.to_string(),
            active_minutes,
        };
        Self {
            year: y.year,
            data_since: y.data_since.map(|d| d.to_string()),
            as_of: y.as_of.map(|d| d.to_string()),
            active_minutes: y.active_minutes,
            active_days: y.active_days,
            sessions: y.sessions,
            turns: y.turns,
            files_changed: y.files_changed,
            lines_added: y.lines_added,
            lines_removed: y.lines_removed,
            projects_active: y.projects_active,
            projects_created: y.projects_created,
            days: y.days.into_iter().map(day).collect(),
            longest_run: y.longest_run.map(|r| YearRunDto {
                days: r.days,
                start: r.start.to_string(),
                end: r.end.to_string(),
            }),
            busiest_day: y.busiest_day.map(day),
            hours: y.hours,
            peak_hour: y.peak_hour,
            late_night_pct: y.late_night_pct,
            weekdays: y.weekdays,
            top_projects: y
                .top_projects
                .into_iter()
                .map(|(project_id, name)| YearTopProjectDto { project_id, name })
                .collect(),
            months: y
                .months
                .into_iter()
                .map(|m| YearMonthDto {
                    month: m.month,
                    active_minutes: m.active_minutes,
                    top_minutes: m.top_minutes,
                    other_minutes: m.other_minutes,
                })
                .collect(),
            projects: y
                .projects
                .into_iter()
                .map(|p| YearProjectDto {
                    project_id: p.project_id,
                    name: p.name,
                    active_minutes: p.active_minutes,
                    share_pct: p.share_pct,
                    active_days: p.active_days,
                    sessions: p.sessions,
                    lines_added: p.lines_added,
                    lines_removed: p.lines_removed,
                    first_date: p.first_date.to_string(),
                    last_date: p.last_date.to_string(),
                    months: p.months,
                    month_minutes: p.month_minutes,
                })
                .collect(),
            agents: y.agents.into_iter().map(Into::into).collect(),
            total_tool_calls: y.total_tool_calls,
            tools: y.tools.into_iter().map(Into::into).collect(),
            tokens: y.tokens.into(),
            models_used: y.models_used,
        }
    }
}

#[tauri::command(async)]
pub fn list_years(state: tauri::State<'_, AppState>) -> CmdResult<YearsDto> {
    let store = state.open_store()?;
    let today = local_date(Utc::now(), &Local, state.core_config()?.day_boundary_hour);
    let years = years_offered(&store.stats_active_dates(false)?);
    let default_year = default_year(today, &years);
    let narratives = crate::cmd_yearly::statuses(&store, &years)?;
    Ok(YearsDto {
        years,
        default_year,
        narratives,
    })
}

#[tauri::command(async)]
pub fn get_year_stats(state: tauri::State<'_, AppState>, year: i32) -> CmdResult<YearStatsDto> {
    let store = state.open_store()?;
    let today = local_date(Utc::now(), &Local, state.core_config()?.day_boundary_hour);
    Ok(load_year_stats(&store, year, today, &Local)?.into())
}

/// Saves the card on screen as a PNG: the web view's snapshot of `rect` (the card), then a save
/// dialog with `file_name`, starting in `start` or else Downloads. The path written, or `None`
/// when the dialog is cancelled.
#[tauri::command]
pub async fn save_year_card_image(
    webview: tauri::Webview,
    rect: Rect,
    prompt: String,
    file_name: String,
    start: Option<String>,
) -> CmdResult<Option<String>> {
    let png = tauri::async_runtime::spawn_blocking(move || snapshot::png(&webview, rect))
        .await
        .map_err(|e| format!("the snapshot task failed: {e}"))??;
    let start = start
        .map(std::path::PathBuf::from)
        .or_else(dirs::download_dir);
    let Some(mut path) = pickers::choose_save_file(prompt, file_name, start).await? else {
        return Ok(None);
    };
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
    {
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(".png");
        path.set_file_name(name);
    }
    std::fs::write(&path, png).map_err(|e| format!("failed to write {}: {e}", path.display()))?;
    Ok(Some(path.to_string_lossy().into_owned()))
}
