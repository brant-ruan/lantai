//! Calendar month activity grouped directly from days, with coverage by ISO week.

use std::collections::{BTreeMap, BTreeSet};

use aj_core::overview::DayOverview;
use aj_store::ReportStatus;

use crate::period::{Month, Week};
use crate::weekly::WeekOverview;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonthOverview {
    pub month: Month,
    pub active_weeks: usize,
    pub reported_weeks: usize,
    pub active_days: usize,
    pub slices: u64,
    pub active_minutes: i64,
    pub unassigned_slices: u64,
    pub report_status: Option<ReportStatus>,
}

impl MonthOverview {
    pub(crate) fn empty(month: Month) -> Self {
        Self {
            month,
            active_weeks: 0,
            reported_weeks: 0,
            active_days: 0,
            slices: 0,
            active_minutes: 0,
            unassigned_slices: 0,
            report_status: None,
        }
    }
}

/// A partial week supplies its own material even without a saved weekly report.
pub fn group_months_from_days(days: &[DayOverview], weeks: &[WeekOverview]) -> Vec<MonthOverview> {
    let reported: BTreeSet<_> = weeks
        .iter()
        .filter(|w| w.report_status.is_some())
        .map(|w| w.week)
        .collect();
    let mut months = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for d in days.iter().filter(|d| d.slices > 0) {
        let Ok(date) = d.local_date.parse() else {
            continue;
        };
        let month = Month::containing(date);
        let week = Week::containing(date);
        let m = months
            .entry(month)
            .or_insert_with(|| MonthOverview::empty(month));
        if seen.insert((month, week)) {
            m.active_weeks += 1;
            if reported.contains(&week) || !month.contains_week(week) {
                m.reported_weeks += 1;
            }
        }
        m.active_days += 1;
        m.slices += d.slices;
        m.active_minutes += d.active_minutes;
        m.unassigned_slices += d.unassigned_slices;
    }
    months.into_values().rev().collect()
}
