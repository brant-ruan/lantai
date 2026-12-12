//! Quarterly reports: written from the monthly reports of the quarter's three months, one
//! request per project (docs/SPEC.md, "Weekly, monthly and quarterly reports"). The pipeline
//! is shared with monthly reports in [`crate::layered`].

mod overview;

pub use overview::{group_months, quarter_overviews, QuarterOverview};

use aj_store::Store;
use anyhow::Result;
use chrono::TimeZone;

use crate::engine::Engine;
use crate::layered::{self, Layer, LayeredEstimate, LayeredResult};
use crate::material::MaterialContext;
use crate::period::{Month, Quarter};
use crate::progress::Progress;
use crate::prompt_library::{KIND_MONTHLY, KIND_QUARTERLY};
use crate::report_io::{self, Staleness};
use crate::warning::Warning;

/// Options of a quarterly report.
pub type QuarterlyOptions = report_io::ReportOptions<Quarter>;
/// A quarterly estimate: its parts are months.
pub type QuarterlyEstimate = LayeredEstimate;
/// A quarterly generation: its parts are months.
pub type QuarterlyResult = LayeredResult;

fn layer(quarter: Quarter) -> Layer<Month> {
    Layer {
        kind: KIND_QUARTERLY,
        part_kind: KIND_MONTHLY,
        key: quarter.key(),
        title: quarter.title(),
        parts: quarter.months().to_vec(),
        missing: |months| Warning::MonthsWithoutReport { months },
    }
}

/// Whether the current quarterly report is out of date. Cheap: reads only monthly reports.
pub fn staleness(
    store: &Store,
    quarter: Quarter,
    project: Option<&str>,
) -> Result<Option<Staleness>> {
    layered::staleness(store, &layer(quarter), project)
}

/// Preview the quarter's monthly report coverage, slice counts and whether the current
/// quarterly report is out of date, without calling any model.
pub fn estimate_quarterly<Tz: TimeZone>(
    store: &Store,
    tz: &Tz,
    quarter: Quarter,
    project: Option<&str>,
    ctx: &MaterialContext,
) -> Result<QuarterlyEstimate>
where
    Tz::Offset: std::fmt::Display,
{
    layered::estimate(store, tz, &layer(quarter), project, ctx)
}

pub fn generate_quarterly<Tz: TimeZone>(
    store: &mut Store,
    engine: &dyn Engine,
    tz: &Tz,
    opts: &QuarterlyOptions,
    progress: &mut dyn FnMut(&Progress),
) -> Result<QuarterlyResult>
where
    Tz::Offset: std::fmt::Display,
{
    layered::generate(store, engine, tz, &layer(opts.period), opts, progress)
}

#[cfg(test)]
mod tests;
