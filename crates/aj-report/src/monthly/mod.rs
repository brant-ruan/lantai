//! Monthly reports use weekly sections for complete weeks and day digests at month boundaries.

mod overview;

pub use overview::{group_months_from_days, MonthOverview};

use aj_store::Store;
use anyhow::Result;
use chrono::{NaiveDate, TimeZone};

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

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct MonthWeek {
    week: Week,
    month: Month,
}

impl layered::Part for MonthWeek {
    fn key(&self) -> String {
        self.week.key()
    }
    fn title(&self) -> String {
        self.week.title()
    }
    fn dates(&self) -> Vec<NaiveDate> {
        self.week
            .dates()
            .into_iter()
            .filter(|d| Month::containing(*d) == self.month)
            .collect()
    }
    fn first_day(&self) -> NaiveDate {
        self.week.monday().max(self.month.first_day())
    }
    fn heading(&self) -> String {
        format!(
            "{} ({} ~ {})",
            self.key(),
            self.first_day().format("%m-%d"),
            self.week
                .sunday()
                .min(self.month.last_day())
                .format("%m-%d")
        )
    }
    fn uses_slices(&self) -> bool {
        !self.month.contains_week(self.week)
    }
}

fn layer(month: Month) -> Layer<MonthWeek> {
    Layer {
        kind: KIND_MONTHLY,
        part_kind: KIND_WEEKLY,
        key: month.key(),
        title: month.title(),
        parts: month
            .weeks()
            .into_iter()
            .map(|week| MonthWeek { week, month })
            .collect(),
        missing: |weeks| Warning::WeeksWithoutReport { weeks },
    }
}

/// Only partial weeks need slice reads when checking freshness.
pub(crate) fn staleness<Tz: TimeZone>(
    store: &Store,
    tz: &Tz,
    month: Month,
    ctx: &MaterialContext,
) -> Result<Option<Staleness>>
where
    Tz::Offset: std::fmt::Display,
{
    let layer = layer(month);
    let mut sections = layered::sections(store, &layer, None)?;
    layered::partial::collect(store, tz, &layer, None, ctx, &mut sections)?;
    report_io::staleness_for_inputs(store, KIND_MONTHLY, &month.key(), None, &sections.current)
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
