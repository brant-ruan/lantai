//! Monthly reports: written from the weekly reports of the month's weeks (the weeks whose
//! Thursday falls in it), one request per project (docs/SPEC.md, "Weekly, monthly and
//! quarterly reports"). The pipeline is shared with quarterly reports in [`crate::layered`].

mod overview;

pub use overview::{group_weeks, month_overviews, MonthOverview};

use aj_store::Store;
use anyhow::Result;
use chrono::TimeZone;

use crate::engine::Engine;
use crate::layered::{self, Layer, LayeredEstimate, LayeredResult};
use crate::material::MaterialContext;
use crate::period::{Month, Week};
use crate::progress::Progress;
use crate::prompt_library::{KIND_MONTHLY, KIND_WEEKLY};
use crate::report_io::{self, Staleness};
use crate::warning::Warning;

/// Options of a monthly report.
pub type MonthlyOptions = report_io::ReportOptions<Month>;
/// A monthly estimate: its parts are weeks.
pub type MonthlyEstimate = LayeredEstimate;
/// A monthly generation: its parts are weeks.
pub type MonthlyResult = LayeredResult;

fn layer(month: Month) -> Layer<Week> {
    Layer {
        kind: KIND_MONTHLY,
        part_kind: KIND_WEEKLY,
        key: month.key(),
        title: month.title(),
        parts: month.weeks(),
        missing: |weeks| Warning::WeeksWithoutReport { weeks },
    }
}

/// Whether the current monthly report is out of date. Cheap: reads only weekly reports.
pub fn staleness(store: &Store, month: Month, project: Option<&str>) -> Result<Option<Staleness>> {
    layered::staleness(store, &layer(month), project)
}

/// Preview the month's weekly report coverage, slice counts and whether the current
/// monthly report is out of date, without calling any model.
pub fn estimate_monthly<Tz: TimeZone>(
    store: &Store,
    tz: &Tz,
    month: Month,
    project: Option<&str>,
    ctx: &MaterialContext,
) -> Result<MonthlyEstimate>
where
    Tz::Offset: std::fmt::Display,
{
    layered::estimate(store, tz, &layer(month), project, ctx)
}

pub fn generate_monthly<Tz: TimeZone>(
    store: &mut Store,
    engine: &dyn Engine,
    tz: &Tz,
    opts: &MonthlyOptions,
    progress: &mut dyn FnMut(&Progress),
) -> Result<MonthlyResult>
where
    Tz::Offset: std::fmt::Display,
{
    layered::generate(store, engine, tz, &layer(opts.period), opts, progress)
}

#[cfg(test)]
mod tests;
