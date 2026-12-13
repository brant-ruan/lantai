//! Year in review narrative commands: the stored review read into parts with its coverage and
//! status, generating it (a report job keyed by the year) and asking for another motto
//! (`aj_report::yearly`).

use aj_report::anchors::MonthAnchor;
use aj_report::period::Year;
use aj_report::prompt_library::KIND_YEARLY;
use aj_report::yearly::{
    self, Chapter, Item, ItemLevel, Narrative, ProjectBlock, ReviewStatus, YearlyOptions,
};
use aj_report::{ReportMode, Warning, DEFAULT_CONCURRENCY};
use aj_store::Store;
use chrono::{Local, Utc};
use serde::Serialize;

use crate::error::CmdResult;
use crate::report_dto::{self, ReportVersionDto};
use crate::report_jobs;
use crate::state::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthAnchorDto {
    pub month: String,
    pub project_id: i64,
}

fn anchors(list: Vec<MonthAnchor>) -> Vec<MonthAnchorDto> {
    list.into_iter()
        .map(|(month, project_id)| MonthAnchorDto { month, project_id })
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YearItemDto {
    /// `milestone` or `memorable` for achievements and key projects' milestones, else `None`.
    pub level: Option<&'static str>,
    pub text: String,
    pub when: String,
    pub anchors: Vec<MonthAnchorDto>,
}

impl From<Item> for YearItemDto {
    fn from(i: Item) -> Self {
        Self {
            level: i.level.map(|l| match l {
                ItemLevel::Milestone => "milestone",
                ItemLevel::Memorable => "memorable",
            }),
            text: i.text,
            when: i.when,
            anchors: anchors(i.anchors),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YearChapterDto {
    pub name: String,
    /// First and last month (1 to 12).
    pub from: u32,
    pub to: u32,
    pub text: String,
    pub anchors: Vec<MonthAnchorDto>,
}

impl From<Chapter> for YearChapterDto {
    fn from(c: Chapter) -> Self {
        Self {
            name: c.name,
            from: c.from,
            to: c.to,
            text: c.text,
            anchors: anchors(c.anchors),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YearProjectBlockDto {
    pub name: String,
    pub key: bool,
    pub stats: String,
    pub essence: String,
    pub items: Vec<YearItemDto>,
}

impl From<ProjectBlock> for YearProjectBlockDto {
    fn from(p: ProjectBlock) -> Self {
        Self {
            name: p.name,
            key: p.key,
            stats: p.stats,
            essence: p.essence,
            items: p.items.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YearNarrativeDto {
    pub title: String,
    pub stats: String,
    pub headline: String,
    /// The lead first, then date order.
    pub achievements: Vec<YearItemDto>,
    pub chapters: Vec<YearChapterDto>,
    pub projects: Vec<YearProjectBlockDto>,
    pub closing: String,
    pub motto: String,
}

impl From<Narrative> for YearNarrativeDto {
    fn from(n: Narrative) -> Self {
        Self {
            title: n.title,
            stats: n.stats,
            headline: n.headline,
            achievements: n.achievements.into_iter().map(Into::into).collect(),
            chapters: n.chapters.into_iter().map(Into::into).collect(),
            projects: n.projects.into_iter().map(Into::into).collect(),
            closing: n.closing,
            motto: n.motto,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YearNarrativeStateDto {
    pub status: ReviewStatus,
    pub narrative: Option<YearNarrativeDto>,
    /// The review as Markdown with month anchors turned into month references, for copying.
    pub copy_markdown: Option<String>,
    /// The model that wrote the current version.
    pub engine: Option<String>,
    pub created_at: Option<String>,
    /// Monthly reports the current version was written from.
    pub months_read: usize,
    /// Months with a monthly report now.
    pub months_reported: Vec<String>,
    /// Active months without a monthly report.
    pub unreported_months: Vec<String>,
    /// Requests a full generation makes.
    pub generate_requests: usize,
    /// Requests an Update makes; `None` when there is nothing to update.
    pub update_requests: Option<usize>,
}

fn narrative_state(store: &Store, year: Year) -> CmdResult<YearNarrativeStateDto> {
    let est = yearly::estimate_yearly(store, &Local, year, Utc::now())?;
    let version = store.current_report_version(KIND_YEARLY, &year.key(), None)?;
    let status = match (&version, &est.staleness) {
        (None, _) => ReviewStatus::NotGenerated,
        (Some(_), Some(_)) => ReviewStatus::Stale,
        (Some(_), None) => ReviewStatus::Current,
    };
    let generate_requests = if est.projects == 0 {
        0
    } else {
        est.projects + 1
    };
    Ok(match version {
        Some(v) => YearNarrativeStateDto {
            status,
            narrative: yearly::read(&v.markdown, &v.language).map(Into::into),
            copy_markdown: Some(yearly::copy_text(&v.markdown, &store.project_names()?)),
            engine: v.engine,
            created_at: Some(v.created_at),
            months_read: v
                .input_manifest
                .as_deref()
                .map(yearly::months_read)
                .unwrap_or(0),
            months_reported: est.months_reported,
            unreported_months: est.unreported_months,
            generate_requests,
            update_requests: est.update_requests,
        },
        None => YearNarrativeStateDto {
            status,
            narrative: None,
            copy_markdown: None,
            engine: None,
            created_at: None,
            months_read: 0,
            months_reported: est.months_reported,
            unreported_months: est.unreported_months,
            generate_requests,
            update_requests: None,
        },
    })
}

/// The year's review: its parts, coverage and status.
#[tauri::command(async)]
pub fn get_year_narrative(
    state: tauri::State<'_, AppState>,
    year: i32,
) -> CmdResult<YearNarrativeStateDto> {
    narrative_state(&state.open_store()?, Year::new(year))
}

/// Every version of the year's review, oldest first, each in the form Copy as Markdown gives
/// (month references that name their project). Restoring one is `restore_report_version`.
#[tauri::command(async)]
pub fn get_year_versions(
    state: tauri::State<'_, AppState>,
    year: i32,
) -> CmdResult<Vec<ReportVersionDto>> {
    let store = state.open_store()?;
    let names = store.project_names()?;
    let mut versions = report_dto::version_dtos(
        &store,
        &state.load_config()?,
        KIND_YEARLY,
        &Year::new(year).key(),
    )?;
    for v in &mut versions {
        v.markdown = yearly::copy_text(&v.markdown, &names);
    }
    Ok(versions)
}

/// Each offered year's review status, for marking the year selector.
pub fn statuses(store: &Store, years: &[i32]) -> CmdResult<Vec<ReviewStatus>> {
    years
        .iter()
        .map(|&y| Ok(yearly::status(store, Year::new(y))?))
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YearGenerationDto {
    pub warnings: Vec<Warning>,
    pub invalid_anchors: usize,
}

/// Generates (or updates) the year's review as the report job keyed by the year.
#[tauri::command]
pub async fn generate_year_narrative(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    year: i32,
    update: Option<bool>,
    engine: Option<String>,
) -> CmdResult<YearGenerationDto> {
    let year = Year::new(year);
    let cfg = state.load_config()?;
    let language = state.report_language(&[])?;
    let data_dir = state.data_dir.clone();
    report_jobs::run(window, &state, year.key(), move |cancel, progress| {
        let engine = cfg.build_engine(engine.as_deref(), &data_dir.join("runner"))?;
        let mut store = Store::open(&data_dir.join(crate::state::DB_FILE))?;
        let opts = YearlyOptions {
            language,
            period: year,
            project: None,
            prompt: None,
            concurrency: DEFAULT_CONCURRENCY,
            dry_run: false,
            budgets: cfg.budgets(),
            cancel: Some(cancel),
            mode: ReportMode::from_update(update.unwrap_or(false)),
            now: Utc::now(),
        };
        let r = yearly::generate_yearly(&mut store, engine.as_ref(), &Local, &opts, progress)?;
        Ok(YearGenerationDto {
            warnings: r.warnings,
            invalid_anchors: r.anchors.invalid,
        })
    })
    .await
}

/// Asks for another motto for the year's review, as the report job keyed by the year.
#[tauri::command]
pub async fn another_year_motto(
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    year: i32,
    engine: Option<String>,
) -> CmdResult<String> {
    let year = Year::new(year);
    let cfg = state.load_config()?;
    let data_dir = state.data_dir.clone();
    report_jobs::run(window, &state, year.key(), move |cancel, progress| {
        let engine = cfg.build_engine(engine.as_deref(), &data_dir.join("runner"))?;
        let mut store = Store::open(&data_dir.join(crate::state::DB_FILE))?;
        let r = yearly::another_motto(&mut store, engine.as_ref(), year, Some(&cancel), progress)?;
        Ok(r.motto)
    })
    .await
}
