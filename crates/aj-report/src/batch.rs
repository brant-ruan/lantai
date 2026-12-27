//! On-demand planning for daily, weekly, monthly and quarterly report batches, without model
//! calls.

use std::collections::HashSet;

use aj_store::Store;
use anyhow::Result;
use chrono::{TimeZone, Utc};

use crate::lang::Language;
use crate::layered::LayeredEstimate;
use crate::material::MaterialContext;
use crate::monthly::estimate_monthly;
use crate::period::{Month, Quarter, Week};
use crate::quarterly::estimate_quarterly;
use crate::report_io;
use crate::rollup::Granularity;
use crate::summarize::Budgets;

mod inputs;
#[cfg(test)]
mod tests;

pub use inputs::InputCache;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportStatus {
    None,
    Draft,
    Final,
}

impl ReportStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Draft => "draft",
            Self::Final => "final",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchAction {
    Generate,
    Update,
    Skip,
}

impl BatchAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Generate => "generate",
            Self::Update => "update",
            Self::Skip => "skip",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchItem {
    pub period_key: String,
    pub has_inputs: bool,
    /// Active parts without a report: weeks of a month, months of a quarter.
    pub missing_parts: Vec<String>,
    pub status: ReportStatus,
    pub stale: bool,
    pub action: BatchAction,
    pub can_regenerate: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchPlan {
    pub items: Vec<BatchItem>,
    pub missing_count: usize,
    pub stale_count: usize,
    pub regenerate_count: usize,
    pub batch_concurrency: usize,
}

/// Decide the smart action from the period’s available input, report status and staleness.
fn decide_action(
    has_inputs: bool,
    status: ReportStatus,
    stale: bool,
    include_final: bool,
) -> BatchAction {
    if !has_inputs {
        return BatchAction::Skip;
    }
    match status {
        ReportStatus::None => BatchAction::Generate,
        ReportStatus::Draft => {
            if stale {
                BatchAction::Update
            } else {
                BatchAction::Skip
            }
        }
        ReportStatus::Final => {
            if include_final && stale {
                BatchAction::Update
            } else {
                BatchAction::Skip
            }
        }
    }
}

fn has_active_slices(store: &Store, date: &str) -> Result<bool> {
    for slice in store.slices_for_date(date)? {
        let Some(session) = store.session(slice.session_id)? else {
            continue;
        };
        if !slice.is_ignored(&session) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Plan distinct periods in input order. A monthly (quarterly) report's availability is
/// determined by usable weekly (monthly) sections, and its staleness is measured against them.
pub fn plan_batch<Tz: TimeZone>(
    store: &Store,
    tz: &Tz,
    granularity: Granularity,
    period_keys: &[String],
    include_final: bool,
    budgets: &Budgets,
    language: &'static Language,
) -> Result<BatchPlan>
where
    Tz::Offset: std::fmt::Display,
{
    Planner {
        cache: None,
        cancelled: &|| false,
    }
    .plan_batch(
        store,
        tz,
        granularity,
        period_keys,
        include_final,
        budgets,
        language,
    )
}

/// Background plans may reuse validated hashes and stop early. The final plan
/// before generation always uses the uncached entry point above.
pub struct Planner<'a> {
    pub cache: Option<&'a InputCache>,
    pub cancelled: &'a dyn Fn() -> bool,
}

impl Planner<'_> {
    fn check_cancelled(&self) -> Result<()> {
        anyhow::ensure!(!(self.cancelled)(), "batch plan superseded");
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn plan_batch<Tz: TimeZone>(
        &self,
        store: &Store,
        tz: &Tz,
        granularity: Granularity,
        period_keys: &[String],
        include_final: bool,
        budgets: &Budgets,
        language: &'static Language,
    ) -> Result<BatchPlan>
    where
        Tz::Offset: std::fmt::Display,
    {
        let kind = granularity.report_kind();
        let mut seen = HashSet::with_capacity(period_keys.len());
        let mut plan = BatchPlan {
            items: Vec::with_capacity(period_keys.len()),
            missing_count: 0,
            stale_count: 0,
            regenerate_count: 0,
            batch_concurrency: budgets.batch_concurrency.max(1),
        };
        let ctx = MaterialContext {
            engine_name: "",
            budgets,
            now: Utc::now(),
            language,
        };

        for key in period_keys {
            self.check_cancelled()?;
            let period = match granularity {
                Granularity::Daily => key.clone(),
                _ => granularity.normalize(key)?,
            };
            if !seen.insert(period.clone()) {
                continue;
            }
            let meta = store.report_meta(kind, &period, None)?;
            let status = match meta.filter(|m| m.current_version_id.is_some()) {
                Some(m) if m.status == aj_store::ReportStatus::Final => ReportStatus::Final,
                Some(_) => ReportStatus::Draft,
                None => ReportStatus::None,
            };

            // A report written from the level below: usable when some part has a report.
            let layered = |e: LayeredEstimate| {
                (
                    e.parts_reported > 0,
                    e.staleness.is_some(),
                    e.unreported_parts,
                )
            };
            let (has_inputs, stale, missing_parts) = match granularity {
                Granularity::Daily | Granularity::Weekly => {
                    let (has_inputs, stale) = store.read_snapshot(|store| {
                        let json = store.current_report_manifest(kind, &period, None)?;
                        if granularity == Granularity::Daily && json.is_none() {
                            return Ok((has_active_slices(store, &period)?, false));
                        }
                        let dates = if granularity == Granularity::Weekly {
                            Week::parse(&period)?
                                .dates()
                                .into_iter()
                                .map(|d| d.to_string())
                                .collect()
                        } else {
                            vec![period.clone()]
                        };
                        let current = self.inputs(store, tz, &dates, language.tag)?;
                        let stale = match json {
                            Some(json) => {
                                report_io::staleness_from_manifest(store, &json, &current)?
                                    .is_some()
                            }
                            None => false,
                        };
                        Ok((!current.is_empty(), stale))
                    })?;
                    (has_inputs, stale, Vec::new())
                }
                Granularity::Monthly => layered(estimate_monthly(
                    store,
                    tz,
                    Month::parse(&period)?,
                    None,
                    &ctx,
                )?),
                Granularity::Quarterly => layered(estimate_quarterly(
                    store,
                    tz,
                    Quarter::parse(&period)?,
                    None,
                    &ctx,
                )?),
            };
            let action = decide_action(has_inputs, status, stale, include_final);
            let can_regenerate = has_inputs && (status != ReportStatus::Final || include_final);
            plan.missing_count += usize::from(action == BatchAction::Generate);
            plan.stale_count += usize::from(action == BatchAction::Update);
            plan.regenerate_count += usize::from(can_regenerate);
            plan.items.push(BatchItem {
                period_key: period,
                has_inputs,
                missing_parts,
                status,
                stale,
                action,
                can_regenerate,
            });
        }

        Ok(plan)
    }
}
