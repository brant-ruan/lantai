//! What the report commands send to the front end: the state of a report (estimate, versions,
//! edits), generation results and export outcomes, and their conversion from `aj-report` types.

use std::path::Path;

use aj_report::daily::DailyEstimate;
use aj_report::edits::ReportEdits;
use aj_report::export::ExportOutcome;
use aj_report::report_io::Staleness;
use aj_report::{versions, AppConfig, DailyResult};
use aj_store::Store;
use serde::Serialize;

use crate::error::CmdResult;

/// What generating would cost and whether the current version is out of date. The fields are
/// shared by every kind; a monthly (quarterly) report counts weeks (months) where the others
/// count digests.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportEstimateDto {
    pub slices_used: usize,
    pub slices_ignored: usize,
    pub digests_cached: usize,
    pub digests_pending: usize,
    /// Of the pending digests, those previously written by another model.
    pub digests_other_model: usize,
    pub digests_reused_other_model: usize,
    pub estimated_chars: usize,
    /// Set when the current version was generated from different material than there is now.
    pub staleness: Option<StalenessDto>,
    /// Active parts without a report yet: weeks of a month, months of a quarter (monthly and
    /// quarterly reports only).
    pub unreported_parts: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StalenessDto {
    pub new_slices: usize,
    pub changed_slices: usize,
    pub removed_slices: usize,
    pub retry_slices: usize,
    pub projects: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportMetaDto {
    pub status: String,
    pub current_version_id: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportVersionDto {
    pub id: i64,
    pub number: u64,
    pub origin: String,
    pub markdown: String,
    pub engine: Option<String>,
    /// Who wrote the sections: one entry, or several after an Update with another model.
    pub writers: Vec<SectionWriterDto>,
    pub prompt_name: Option<String>,
    pub prompt_snapshot: Option<String>,
    /// The language the version is written in.
    pub language: String,
    pub created_at: String,
    pub is_current: bool,
    /// Lines the user wrote rather than the model; only on the current version, and only
    /// when its manifest allows telling them apart.
    pub edits: Option<ReportEditsDto>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionWriterDto {
    /// `None` for sections kept from a version that did not record its model.
    pub engine: Option<String>,
    /// The model aliases that produce `engine` now (empty when none does).
    pub aliases: Vec<String>,
    /// Current names of the projects whose sections it wrote; empty when not recorded.
    pub projects: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportEditsDto {
    pub lines: Vec<LineEditDto>,
    pub removed: Vec<RemovedLinesDto>,
}

/// A line of the displayed Markdown (0-based, split on `\n`) the user added or rewrote.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LineEditDto {
    pub line: usize,
    /// The generated line it rewrote; absent for an added line.
    pub original: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovedLinesDto {
    pub heading_line: usize,
    pub lines: Vec<String>,
}

/// A daily, weekly, monthly or quarterly report as the report panel shows it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportStateDto {
    pub title: String,
    pub estimate: ReportEstimateDto,
    pub meta: Option<ReportMetaDto>,
    pub versions: Vec<ReportVersionDto>,
    pub default_export_path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnchorCheckDto {
    pub total: usize,
    pub invalid: usize,
}

impl From<aj_report::anchors::AnchorCheck> for AnchorCheckDto {
    fn from(a: aj_report::anchors::AnchorCheck) -> Self {
        Self {
            total: a.total,
            invalid: a.invalid,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyResultDto {
    pub markdown: String,
    pub slices_used: usize,
    pub slices_ignored: usize,
    pub digests_cached: usize,
    pub digests_generated: usize,
    pub digests_incremental: usize,
    pub digests_passthrough: usize,
    pub slices_split: usize,
    pub parts_generated: usize,
    pub parts_cached: usize,
    pub projects_condensed: usize,
    pub briefs_cached: usize,
    pub suggestions_made: usize,
    pub updated: bool,
    pub projects_written: Vec<String>,
    pub sections_kept: usize,
    pub warnings: Vec<aj_report::Warning>,
    pub anchors: AnchorCheckDto,
    pub stage2_prompt_chars: usize,
    pub version_id: Option<i64>,
    pub prompt_name: String,
}

impl From<DailyResult> for DailyResultDto {
    fn from(r: DailyResult) -> Self {
        Self {
            markdown: r.markdown,
            slices_used: r.slices_used,
            slices_ignored: r.slices_ignored,
            digests_cached: r.stage1.digests_cached,
            digests_generated: r.stage1.digests_generated,
            digests_incremental: r.stage1.digests_incremental,
            digests_passthrough: r.stage1.digests_passthrough,
            slices_split: r.stage1.slices_split,
            parts_generated: r.stage1.parts_generated,
            parts_cached: r.stage1.parts_cached,
            projects_condensed: r.projects_condensed,
            briefs_cached: r.briefs_cached,
            suggestions_made: r.stage1.suggestions_made,
            updated: r.updated,
            projects_written: r.projects_written,
            sections_kept: r.sections_kept,
            warnings: r.warnings,
            anchors: r.anchors.into(),
            stage2_prompt_chars: r.stage2_prompt_chars,
            version_id: r.version_id,
            prompt_name: r.prompt_name,
        }
    }
}

/// The outcome of a weekly, monthly or quarterly report run; the report itself is read back with its state.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodResultDto {
    pub slices_used: usize,
    pub projects_written: Vec<String>,
    pub sections_kept: usize,
    pub updated: bool,
    pub warnings: Vec<aj_report::Warning>,
    pub anchors: AnchorCheckDto,
    pub version_id: Option<i64>,
}

impl From<aj_report::weekly::WeeklyResult> for PeriodResultDto {
    fn from(r: aj_report::weekly::WeeklyResult) -> Self {
        Self {
            slices_used: r.slices_used,
            projects_written: r.projects_written,
            sections_kept: r.sections_kept,
            updated: r.updated,
            warnings: r.warnings,
            anchors: r.anchors.into(),
            version_id: r.version_id,
        }
    }
}

impl From<aj_report::layered::LayeredResult> for PeriodResultDto {
    fn from(r: aj_report::layered::LayeredResult) -> Self {
        Self {
            slices_used: r.slices_used,
            projects_written: r.projects_written,
            sections_kept: r.sections_kept,
            updated: r.updated,
            warnings: r.warnings,
            anchors: r.anchors.into(),
            version_id: r.version_id,
        }
    }
}

/// A slice background pre-digest may digest: it takes part in reports and has no digest the
/// chosen model would reuse.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreDigestCandidateDto {
    pub slice_id: i64,
    pub agent: String,
    /// When its last turn ended; pre-digest waits until the session has been quiet a while.
    pub ended_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResultDto {
    pub status: String,
    pub path: String,
    pub bytes: Option<usize>,
    pub existing_markdown: Option<String>,
}

impl From<ExportOutcome> for ExportResultDto {
    fn from(outcome: ExportOutcome) -> Self {
        match outcome {
            ExportOutcome::Written { path, bytes } => Self {
                status: "written".into(),
                path: path.to_string_lossy().into_owned(),
                bytes: Some(bytes),
                existing_markdown: None,
            },
            ExportOutcome::Conflict {
                path,
                existing_markdown,
            } => Self {
                status: "conflict".into(),
                path: path.to_string_lossy().into_owned(),
                bytes: None,
                existing_markdown: Some(existing_markdown),
            },
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRollupEntryDto {
    /// The period key (a date or a week key) and its readable label.
    pub period: String,
    pub label: String,
    pub status: String,
    pub markdown: String,
    pub updated_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRollupDto {
    pub project_id: i64,
    pub project_name: String,
    pub period_key: String,
    /// `daily` or `weekly`: which reports the entries come from.
    pub granularity: String,
    pub entries: Vec<ProjectRollupEntryDto>,
    pub unreported_periods: Vec<String>,
    pub combined_markdown: String,
    pub default_export_path: String,
}

impl From<ReportEdits> for ReportEditsDto {
    fn from(e: ReportEdits) -> Self {
        Self {
            lines: e
                .lines
                .into_iter()
                .map(|l| LineEditDto {
                    line: l.line,
                    original: l.original,
                })
                .collect(),
            removed: e
                .removed
                .into_iter()
                .map(|r| RemovedLinesDto {
                    heading_line: r.heading_line,
                    lines: r.lines,
                })
                .collect(),
        }
    }
}

impl From<Staleness> for StalenessDto {
    fn from(s: Staleness) -> Self {
        Self {
            new_slices: s.new_slices,
            changed_slices: s.changed_slices,
            removed_slices: s.removed_slices,
            retry_slices: s.retry_slices,
            projects: s.projects,
        }
    }
}

impl From<DailyEstimate> for ReportEstimateDto {
    fn from(est: DailyEstimate) -> Self {
        Self {
            slices_used: est.slices_used,
            slices_ignored: est.slices_ignored,
            digests_cached: est.digests_cached,
            digests_pending: est.digests_pending,
            digests_other_model: est.digests_other_model,
            digests_reused_other_model: est.digests_reused_other_model,
            estimated_chars: est.estimated_chars,
            staleness: est.staleness.map(Into::into),
            unreported_parts: Vec::new(),
        }
    }
}

/// The whole state of the report of `report_type` for `period_key` (not scoped to a project).
pub fn report_state(
    store: &Store,
    cfg: &AppConfig,
    report_type: &str,
    period_key: &str,
    language: &aj_report::lang::Language,
    estimate: ReportEstimateDto,
    default_export_path: &Path,
) -> CmdResult<ReportStateDto> {
    let meta = store
        .report_meta(report_type, period_key, None)?
        .map(|m| ReportMetaDto {
            status: m.status.to_string(),
            current_version_id: m.current_version_id,
        });
    Ok(ReportStateDto {
        title: aj_report::structure::report_title(report_type, period_key, language),
        estimate,
        meta,
        versions: version_dtos(store, cfg, report_type, period_key)?,
        default_export_path: default_export_path.to_string_lossy().into_owned(),
    })
}

/// Every version of the report of `report_type` for `period_key` (not scoped to a project), as
/// the version history lists them, oldest first.
pub fn version_dtos(
    store: &Store,
    cfg: &AppConfig,
    report_type: &str,
    period_key: &str,
) -> CmdResult<Vec<ReportVersionDto>> {
    Ok(
        versions::shown_versions(store, report_type, period_key, None)?
            .into_iter()
            .map(|s| ReportVersionDto {
                id: s.version.id,
                number: s.version.number,
                origin: s.version.origin.to_string(),
                markdown: s.markdown,
                engine: s.version.engine,
                writers: s
                    .writers
                    .into_iter()
                    .map(|w| SectionWriterDto {
                        aliases: w
                            .engine
                            .as_deref()
                            .map(|e| cfg.aliases_for_engine(e))
                            .unwrap_or_default(),
                        engine: w.engine,
                        projects: w.projects,
                    })
                    .collect(),
                prompt_name: s.version.prompt_name,
                prompt_snapshot: s.version.prompt_snapshot,
                language: s.version.language,
                created_at: s.version.created_at,
                is_current: s.version.is_current,
                edits: s.edits.map(Into::into),
            })
            .collect(),
    )
}
