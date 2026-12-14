//! Per-quarter overview rows for browsing: the month overviews grouped into quarters, with the
//! status of each quarter's report.

use std::collections::BTreeMap;

use aj_store::{ReportStatus, Store};
use anyhow::Result;

use crate::monthly::{month_overviews, MonthOverview};
use crate::period::Quarter;
use crate::prompt_library::KIND_QUARTERLY;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarterOverview {
    pub quarter: Quarter,
    pub active_months: usize,
    pub reported_months: usize,
    pub active_days: usize,
    pub slices: u64,
    pub active_minutes: i64,
    pub unassigned_slices: u64,
    pub report_status: Option<ReportStatus>,
}

impl QuarterOverview {
    pub(crate) fn empty(quarter: Quarter) -> Self {
        Self {
            quarter,
            active_months: 0,
            reported_months: 0,
            active_days: 0,
            slices: 0,
            active_minutes: 0,
            unassigned_slices: 0,
            report_status: None,
        }
    }
}

/// Group month overviews into quarters, newest quarter first. Pure logic; the report status
/// is left empty.
pub fn group_months(months: &[MonthOverview]) -> Vec<QuarterOverview> {
    let mut quarters: BTreeMap<Quarter, QuarterOverview> = BTreeMap::new();
    for m in months {
        let quarter = m.month.quarter();
        let q = quarters
            .entry(quarter)
            .or_insert_with(|| QuarterOverview::empty(quarter));
        q.active_months += 1;
        if m.report_status.is_some() {
            q.reported_months += 1;
        }
        q.active_days += m.active_days;
        q.slices += m.slices;
        q.active_minutes += m.active_minutes;
        q.unassigned_slices += m.unassigned_slices;
    }
    quarters.into_values().rev().collect()
}

/// Every quarter with activity, newest first, with its report status.
pub fn quarter_overviews(store: &Store) -> Result<Vec<QuarterOverview>> {
    let mut quarters = group_months(&month_overviews(store)?);
    for q in &mut quarters {
        q.report_status = store
            .report_meta(KIND_QUARTERLY, &q.quarter.key(), None)?
            .map(|meta| meta.status);
    }
    Ok(quarters)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::period::Month;

    fn month(key: &str, days: usize, minutes: i64, reported: bool) -> MonthOverview {
        MonthOverview {
            month: Month::parse(key).unwrap(),
            active_weeks: 2,
            reported_weeks: 1,
            active_days: days,
            slices: 3,
            active_minutes: minutes,
            unassigned_slices: 1,
            report_status: reported.then_some(ReportStatus::Draft),
        }
    }

    #[test]
    fn months_group_into_quarters_newest_first() {
        let quarters = group_months(&[
            month("2027-01", 2, 30, false),
            month("2026-12", 4, 60, true),
            month("2026-10", 3, 40, false),
            month("2026-09", 1, 10, true),
        ]);
        let keys: Vec<String> = quarters.iter().map(|q| q.quarter.key()).collect();
        assert_eq!(keys, ["2027-Q1", "2026-Q4", "2026-Q3"]);
        let q4 = &quarters[1];
        assert_eq!(q4.active_months, 2);
        assert_eq!(q4.reported_months, 1);
        assert_eq!(q4.active_days, 7);
        assert_eq!(q4.slices, 6);
        assert_eq!(q4.active_minutes, 100);
        assert_eq!(q4.unassigned_slices, 2);
    }
}
