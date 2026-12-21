//! Load the sidebar's four period lists together or refresh one after a note edit.

use aj_core::slice::local_date;
use aj_report::period::{Month, Quarter, Week};
use aj_report::rollup::Granularity;
use chrono::{Datelike, Local, Utc};
use serde::Serialize;

use crate::error::CmdResult;
use crate::state::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayOverviewDto {
    pub local_date: String,
    pub slices: u64,
    pub ignored_slices: u64,
    pub active_minutes: i64,
    pub unassigned_slices: u64,
    pub report_status: Option<String>,
    /// Top-level notes and annotations people wrote for the day.
    pub notes: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekOverviewDto {
    pub notes: u64,
    pub week: String,
    pub monday: String,
    pub sunday: String,
    pub active_days: usize,
    pub slices: u64,
    pub active_minutes: i64,
    pub unassigned_slices: u64,
    pub report_status: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthOverviewDto {
    pub notes: u64,
    pub month: String,
    pub first_week: String,
    pub last_week: String,
    pub active_weeks: usize,
    pub reported_weeks: usize,
    pub active_days: usize,
    pub slices: u64,
    pub active_minutes: i64,
    pub unassigned_slices: u64,
    pub report_status: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuarterOverviewDto {
    pub notes: u64,
    pub quarter: String,
    /// Its three months, in order.
    pub months: Vec<String>,
    pub active_months: usize,
    pub reported_months: usize,
    pub active_days: usize,
    pub slices: u64,
    pub active_minutes: i64,
    pub unassigned_slices: u64,
    pub report_status: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SidebarDto {
    pub today: String,
    pub days: Vec<DayOverviewDto>,
    pub current_week: String,
    pub weeks: Vec<WeekOverviewDto>,
    pub current_month: String,
    pub months: Vec<MonthOverviewDto>,
    pub current_quarter: String,
    pub quarters: Vec<QuarterOverviewDto>,
}

#[tauri::command(async)]
pub fn list_sidebar(
    state: tauri::State<'_, AppState>,
    include_ignored: bool,
    only: Option<String>,
) -> CmdResult<SidebarDto> {
    let only = only.as_deref().map(Granularity::parse).transpose()?;
    let store = state.open_store()?;
    let lists = aj_report::sidebar::load(&store, include_ignored, only)?;
    let today = local_date(Utc::now(), &Local, state.core_config()?.day_boundary_hour);
    Ok(SidebarDto {
        today: today.to_string(),
        days: lists
            .days
            .into_iter()
            .map(|r| DayOverviewDto {
                local_date: r.period.local_date,
                slices: r.period.slices,
                ignored_slices: r.period.ignored_slices,
                active_minutes: r.period.active_minutes,
                unassigned_slices: r.period.unassigned_slices,
                report_status: r.period.report_status.map(|s| s.to_string()),
                notes: r.notes,
            })
            .collect(),
        current_week: Week::containing(today).key(),
        weeks: lists
            .weeks
            .into_iter()
            .map(
                |aj_report::sidebar::Row { period: w, notes }| WeekOverviewDto {
                    notes,
                    week: w.week.key(),
                    monday: w.week.monday().to_string(),
                    sunday: w.week.sunday().to_string(),
                    active_days: w.active_days,
                    slices: w.slices,
                    active_minutes: w.active_minutes,
                    unassigned_slices: w.unassigned_slices,
                    report_status: w.report_status.map(|s| s.to_string()),
                },
            )
            .collect(),
        current_month: Month::containing(today).key(),
        months: lists
            .months
            .into_iter()
            .map(|aj_report::sidebar::Row { period: m, notes }| {
                let weeks = m.month.weeks();
                let first_week = weeks
                    .first()
                    .map(|w| format!("W{:02}", w.monday().iso_week().week()))
                    .unwrap_or_default();
                let last_week = weeks
                    .last()
                    .map(|w| format!("W{:02}", w.monday().iso_week().week()))
                    .unwrap_or_default();
                MonthOverviewDto {
                    notes,
                    month: m.month.key(),
                    first_week,
                    last_week,
                    active_weeks: m.active_weeks,
                    reported_weeks: m.reported_weeks,
                    active_days: m.active_days,
                    slices: m.slices,
                    active_minutes: m.active_minutes,
                    unassigned_slices: m.unassigned_slices,
                    report_status: m.report_status.map(|s| s.to_string()),
                }
            })
            .collect(),
        current_quarter: Quarter::containing(today).key(),
        quarters: lists
            .quarters
            .into_iter()
            .map(
                |aj_report::sidebar::Row { period: q, notes }| QuarterOverviewDto {
                    notes,
                    quarter: q.quarter.key(),
                    months: q.quarter.months().iter().map(Month::key).collect(),
                    active_months: q.active_months,
                    reported_months: q.reported_months,
                    active_days: q.active_days,
                    slices: q.slices,
                    active_minutes: q.active_minutes,
                    unassigned_slices: q.unassigned_slices,
                    report_status: q.report_status.map(|s| s.to_string()),
                },
            )
            .collect(),
    })
}
