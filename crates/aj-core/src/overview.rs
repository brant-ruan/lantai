//! Per-day overview rows for browsing, with active time deduplicated across parallel sessions.
//!
//! The store counts each day's slices; this module adds the day's active time as the union of
//! its active intervals, matching the statistics dashboard and report stat lines.

use aj_store::{DayCounts, ReportStatus, Store};
use anyhow::Result;
use std::collections::HashMap;

use crate::slice::union_minutes;

/// One active day: the store's counts, and active time that counts overlapping sessions once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayOverview {
    pub local_date: String,
    /// Slices taking part in reports.
    pub slices: u64,
    pub ignored_slices: u64,
    /// Union of the active intervals of the slices taking part in reports.
    pub active_minutes: i64,
    /// Slices taking part in reports that have no project and whose session was not assigned
    /// to none.
    pub unassigned_slices: u64,
    pub report_status: Option<ReportStatus>,
}

impl DayOverview {
    fn new(counts: DayCounts, active_minutes: i64) -> Self {
        Self {
            local_date: counts.local_date,
            slices: counts.slices,
            ignored_slices: counts.ignored_slices,
            active_minutes,
            unassigned_slices: counts.unassigned_slices,
            report_status: counts.report_status,
        }
    }
}

/// Every active day, newest first. `active_minutes` counts overlapping time once.
pub fn day_overviews(store: &Store, include_ignored: bool) -> Result<Vec<DayOverview>> {
    let days = store.day_counts(include_ignored)?;
    // Days are ordered newest first.
    let (Some(newest), Some(oldest)) = (days.first(), days.last()) else {
        return Ok(Vec::new());
    };
    let mut by_day: HashMap<String, Vec<_>> = HashMap::new();
    for s in store.stats_slices(Some(&oldest.local_date), Some(&newest.local_date), false)? {
        by_day
            .entry(s.local_date)
            .or_default()
            .extend(s.active_intervals);
    }
    Ok(days
        .into_iter()
        .map(|d| {
            let minutes = by_day.remove(&d.local_date).map_or(0, union_minutes);
            DayOverview::new(d, minutes)
        })
        .collect())
}
