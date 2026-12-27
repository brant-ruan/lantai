//! Join activity with saved reports and written notes only after grouping by period.
//! These rows are for browsing and never feed the next level's activity statistics.

use crate::human::period_kind;
use crate::monthly::{group_months_from_days, MonthOverview};
use crate::period::{Month, Quarter, Week};
use crate::prompt_library::{KIND_DAILY, KIND_MONTHLY, KIND_QUARTERLY, KIND_WEEKLY};
use crate::quarterly::{group_months, QuarterOverview};
use crate::rollup::Granularity;
use crate::weekly::{group_days, WeekOverview};
use aj_core::overview::{day_overviews, DayOverview};
use aj_store::{HumanCountRow, ReportStatus, Store};
use anyhow::Result;
use std::collections::{btree_map::Entry, BTreeMap};

#[derive(Debug, PartialEq, Eq)]
pub struct Row<T> {
    pub period: T,
    pub notes: u64,
}

fn rows<T>(
    store: &Store,
    kind: &str,
    activity: Vec<T>,
    reports: impl IntoIterator<Item = (String, ReportStatus)>,
    key: impl Fn(&T) -> String,
    empty: impl Fn(&str, Option<ReportStatus>) -> Result<T>,
) -> Result<Vec<Row<T>>> {
    let active = activity.into_iter().map(|a| (key(&a), a));
    merge(
        active,
        reports,
        store.human_counts(period_kind(kind)?)?,
        empty,
    )
}

fn merge<T>(
    activity: impl IntoIterator<Item = (String, T)>,
    reports: impl IntoIterator<Item = (String, ReportStatus)>,
    counts: Vec<HumanCountRow>,
    empty: impl Fn(&str, Option<ReportStatus>) -> Result<T>,
) -> Result<Vec<Row<T>>> {
    let mut rows: BTreeMap<_, _> = activity
        .into_iter()
        .map(|(k, period)| (k, Row { period, notes: 0 }))
        .collect();
    // Active periods already carry their report status.
    for (k, status) in reports {
        if let Entry::Vacant(e) = rows.entry(k) {
            let period = empty(e.key(), Some(status))?;
            e.insert(Row { period, notes: 0 });
        }
    }
    for c in counts {
        if let Some(row) = rows.get_mut(&c.period_key) {
            row.notes = c.notes;
        } else {
            let period = empty(&c.period_key, None)?;
            rows.insert(
                c.period_key,
                Row {
                    period,
                    notes: c.notes,
                },
            );
        }
    }
    Ok(rows.into_values().rev().collect())
}

/// Active subperiods need their status before grouping. Keep the complete set
/// for adding saved reports whose activity is no longer present.
fn attach_statuses<T>(
    store: &Store,
    kind: &str,
    periods: &mut [T],
    fields: impl Fn(&mut T) -> (String, &mut Option<ReportStatus>),
) -> Result<BTreeMap<String, ReportStatus>> {
    let reports: BTreeMap<_, _> = store.report_statuses(kind)?.into_iter().collect();
    for period in periods {
        let (key, status) = fields(period);
        *status = reports.get(&key).copied();
    }
    Ok(reports)
}

#[derive(Default)]
pub struct Lists {
    pub days: Vec<Row<DayOverview>>,
    pub weeks: Vec<Row<WeekOverview>>,
    pub months: Vec<Row<MonthOverview>>,
    pub quarters: Vec<Row<QuarterOverview>>,
}

/// A full refresh shares the daily activity. A note edit requests just one level.
/// Join report status before counting reported parts, but add rows without activity
/// only after the next level has its input.
pub fn load(store: &Store, include_ignored: bool, only: Option<Granularity>) -> Result<Lists> {
    let mut lists = Lists::default();
    let show = |g| only.is_none() || only == Some(g);
    let days = day_overviews(store, include_ignored && show(Granularity::Daily))?;
    let mut weeks = group_days(&days);
    let reports_weekly = if only == Some(Granularity::Daily) {
        BTreeMap::new()
    } else {
        attach_statuses(store, KIND_WEEKLY, &mut weeks, |p| {
            (p.week.key(), &mut p.report_status)
        })?
    };
    let mut months = if show(Granularity::Monthly) || show(Granularity::Quarterly) {
        group_months_from_days(&days, &weeks)
    } else {
        Vec::new()
    };
    if show(Granularity::Daily) {
        lists.days = rows(
            store,
            KIND_DAILY,
            days,
            store.report_statuses(KIND_DAILY)?,
            |d| d.local_date.clone(),
            |key, report_status| {
                Ok(DayOverview {
                    local_date: key.into(),
                    slices: 0,
                    ignored_slices: 0,
                    active_minutes: 0,
                    unassigned_slices: 0,
                    report_status,
                })
            },
        )?;
        if only.is_some() {
            return Ok(lists);
        }
    }
    if show(Granularity::Weekly) {
        lists.weeks = rows(
            store,
            KIND_WEEKLY,
            weeks,
            reports_weekly,
            |p| p.week.key(),
            |key, report_status| {
                Ok(WeekOverview {
                    report_status,
                    ..WeekOverview::empty(Week::parse(key)?)
                })
            },
        )?;
        if only.is_some() {
            return Ok(lists);
        }
    }
    let reports = attach_statuses(store, KIND_MONTHLY, &mut months, |p| {
        (p.month.key(), &mut p.report_status)
    })?;
    let mut quarters = group_months(&months);
    if show(Granularity::Monthly) {
        lists.months = rows(
            store,
            KIND_MONTHLY,
            months,
            reports,
            |p| p.month.key(),
            |key, report_status| {
                Ok(MonthOverview {
                    report_status,
                    ..MonthOverview::empty(Month::parse(key)?)
                })
            },
        )?;
        if only.is_some() {
            return Ok(lists);
        }
    }
    let reports = attach_statuses(store, KIND_QUARTERLY, &mut quarters, |p| {
        (p.quarter.key(), &mut p.report_status)
    })?;
    if show(Granularity::Quarterly) {
        lists.quarters = rows(
            store,
            KIND_QUARTERLY,
            quarters,
            reports,
            |p| p.quarter.key(),
            |key, report_status| {
                Ok(QuarterOverview {
                    report_status,
                    ..QuarterOverview::empty(Quarter::parse(key)?)
                })
            },
        )?;
    }
    Ok(lists)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aj_store::{HumanPosition, NewHumanRoot, NewReportVersion, ReportOrigin};

    #[test]
    fn activity_and_notes_share_one_row_in_newest_first_order() {
        let rows = merge(
            [("2026-11-20".into(), 3), ("2026-11-18".into(), 1)],
            vec![],
            vec![
                HumanCountRow {
                    period_key: "2026-11-19".into(),
                    notes: 2,
                },
                HumanCountRow {
                    period_key: "2026-11-20".into(),
                    notes: 1,
                },
            ],
            |_, _| Ok(0),
        )
        .unwrap();
        let got: Vec<_> = rows.iter().map(|r| (r.period, r.notes)).collect();
        assert_eq!(got, [(3, 1), (0, 2), (1, 0)]);
    }

    #[test]
    fn blank_drafts_written_children_deletion_and_restore_are_local_to_one_period() {
        let mut store = Store::open_in_memory().unwrap();
        let counts = |s: &Store| {
            let lists = load(s, false, None).unwrap();
            [
                lists.days.len(),
                lists.weeks.len(),
                lists.months.len(),
                lists.quarters.len(),
            ]
        };
        for (i, (kind, key)) in [
            ("day", "2026-12-11"),
            ("week", "2026-W50"),
            ("month", "2026-12"),
            ("quarter", "2026-Q4"),
        ]
        .into_iter()
        .enumerate()
        {
            let id = store
                .insert_human_root(&NewHumanRoot {
                    period_kind: kind,
                    period_key: key,
                    project_id: None,
                    attach_json: None,
                    position: HumanPosition::Bottom,
                    sort_key: "a",
                    body: " \t",
                })
                .unwrap();
            assert_eq!(counts(&store), [0; 4]);
            let mut expected = [0; 4];
            expected[i] = 1;
            store.update_human_body(id, "written").unwrap();
            assert_eq!(counts(&store), expected);
            store.insert_human_child(id, "b", "detail").unwrap();
            store.update_human_body(id, "").unwrap();
            assert_eq!(counts(&store), expected);
            let removed = store.delete_human_nodes(&[id]).unwrap();
            assert_eq!(counts(&store), [0; 4]);
            store.restore_human_nodes(&removed).unwrap();
            assert_eq!(counts(&store), expected);
            store.delete_human_nodes(&[id]).unwrap();
        }
    }

    #[test]
    fn shared_activity_excludes_ignored_days_unions_intervals_and_tracks_reported_parts() {
        use aj_core::{slice::reslice_session, Config};
        use aj_ir::{AgentId, IrEvent};
        use chrono::Utc;

        let mut store = Store::open_in_memory().unwrap();
        // Monday and Tuesday belong to the first ISO week of the next year.
        for (name, date, start, end, ignored) in [
            ("first", "2025-12-29", "10:00", "10:10", false),
            ("second", "2025-12-29", "10:05", "10:15", false),
            ("ignored", "2025-12-29", "10:10", "10:30", true),
            ("next", "2025-12-30", "10:00", "10:10", true),
            ("other", "2025-12-01", "10:00", "10:15", true),
        ] {
            let events = [
                IrEvent::TurnStart {
                    source_event_id: "start".into(),
                    timestamp: format!("{date}T{start}:00Z").parse().unwrap(),
                    user_prompt: "request".into(),
                },
                IrEvent::AgentMessage {
                    source_event_id: "end".into(),
                    timestamp: format!("{date}T{end}:00Z").parse().unwrap(),
                    text: "done".into(),
                },
            ];
            let id = store
                .ingest(&AgentId::CLAUDE, name, &events)
                .unwrap()
                .session_id;
            reslice_session(&store, id, &Config::default(), &Utc).unwrap();
            store.set_session_ignored(id, ignored).unwrap();
        }
        for (report_type, period_key) in [(KIND_WEEKLY, "2026-W01"), (KIND_MONTHLY, "2025-12")] {
            save_report(&mut store, report_type, period_key);
        }
        let lists = load(&store, true, None).unwrap();
        assert_eq!(lists.days.len(), 3);
        let busy = &lists.days[1].period;
        assert_eq!(
            (busy.slices, busy.ignored_slices, busy.active_minutes),
            (2, 1, 15)
        );
        assert_eq!(lists.weeks.len(), 1);
        let week = &lists.weeks[0].period;
        assert_eq!(
            (week.active_days, week.slices, week.active_minutes),
            (1, 2, 15)
        );
        assert_eq!(lists.months[0].period.month.key(), "2025-12");
        assert_eq!(lists.months[0].period.reported_weeks, 1);
        assert_eq!(lists.quarters[0].period.reported_months, 1);
        assert_eq!(load(&store, false, None).unwrap().days.len(), 1);
        let scoped = |kind| load(&store, true, Some(kind)).unwrap();
        let daily = scoped(Granularity::Daily);
        assert!(daily.months.is_empty() && daily.weeks.is_empty() && daily.quarters.is_empty());
        assert_eq!(daily.days, lists.days);
        assert_eq!(scoped(Granularity::Weekly).weeks, lists.weeks);
        assert_eq!(scoped(Granularity::Monthly).months, lists.months);
        assert_eq!(scoped(Granularity::Quarterly).quarters, lists.quarters);
    }

    fn save_report(store: &mut Store, report_type: &str, period_key: &str) {
        store
            .save_report_version(&NewReportVersion {
                report_type,
                period_key,
                project_id: None,
                origin: ReportOrigin::Generated,
                markdown: "# Week",
                engine: None,
                input_hash: None,
                prompt_id: None,
                prompt_name: None,
                prompt_snapshot: None,
                input_manifest: None,
                language: "en",
            })
            .unwrap();
    }

    #[test]
    fn saved_report_survives_without_activity() {
        let mut store = Store::open_in_memory().unwrap();
        save_report(&mut store, KIND_WEEKLY, "2026-W50");
        let rows = load(&store, false, None).unwrap().weeks;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].period.report_status, Some(ReportStatus::Draft));
        assert_eq!(rows[0].period.active_days, 0);
        assert!(load(&store, false, None).unwrap().months.is_empty());
    }
}
