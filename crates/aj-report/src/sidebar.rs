//! Join activity with saved reports and written notes only after grouping by period.
//! These rows are for browsing and never feed the next level's activity statistics.

use crate::human::period_kind;
use crate::monthly::{month_overviews, MonthOverview};
use crate::period::{Month, Quarter, Week};
use crate::prompt_library::{KIND_DAILY, KIND_MONTHLY, KIND_QUARTERLY, KIND_WEEKLY};
use crate::quarterly::{quarter_overviews, QuarterOverview};
use crate::weekly::{week_overviews, WeekOverview};
use aj_core::overview::{day_overviews, DayOverview};
use aj_store::{HumanCountRow, ReportStatus, Store};
use anyhow::Result;
use std::collections::{btree_map::Entry, BTreeMap};

pub struct Row<T> {
    pub period: T,
    pub notes: u64,
}

fn rows<T>(
    store: &Store,
    kind: &str,
    activity: Vec<T>,
    key: impl Fn(&T) -> String,
    empty: impl Fn(&str, Option<ReportStatus>) -> Result<T>,
) -> Result<Vec<Row<T>>> {
    let active = activity.into_iter().map(|a| (key(&a), a));
    merge(
        active,
        store.report_statuses(kind)?,
        store.human_counts(period_kind(kind)?)?,
        empty,
    )
}

fn merge<T>(
    activity: impl IntoIterator<Item = (String, T)>,
    reports: Vec<(String, ReportStatus)>,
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

pub fn days(store: &Store, include_ignored: bool) -> Result<Vec<Row<DayOverview>>> {
    rows(
        store,
        KIND_DAILY,
        day_overviews(store, include_ignored)?,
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
    )
}

pub fn weeks(store: &Store) -> Result<Vec<Row<WeekOverview>>> {
    rows(
        store,
        KIND_WEEKLY,
        week_overviews(store)?,
        |p| p.week.key(),
        |key, report_status| {
            Ok(WeekOverview {
                report_status,
                ..WeekOverview::empty(Week::parse(key)?)
            })
        },
    )
}

pub fn months(store: &Store) -> Result<Vec<Row<MonthOverview>>> {
    rows(
        store,
        KIND_MONTHLY,
        month_overviews(store)?,
        |p| p.month.key(),
        |key, report_status| {
            Ok(MonthOverview {
                report_status,
                ..MonthOverview::empty(Month::parse(key)?)
            })
        },
    )
}

pub fn quarters(store: &Store) -> Result<Vec<Row<QuarterOverview>>> {
    rows(
        store,
        KIND_QUARTERLY,
        quarter_overviews(store)?,
        |p| p.quarter.key(),
        |key, report_status| {
            Ok(QuarterOverview {
                report_status,
                ..QuarterOverview::empty(Quarter::parse(key)?)
            })
        },
    )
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
            [
                days(s, false).unwrap().len(),
                weeks(s).unwrap().len(),
                months(s).unwrap().len(),
                quarters(s).unwrap().len(),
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
    fn saved_report_survives_without_activity() {
        let mut store = Store::open_in_memory().unwrap();
        store
            .save_report_version(&NewReportVersion {
                report_type: KIND_WEEKLY,
                period_key: "2026-W50",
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
        let rows = weeks(&store).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].period.report_status, Some(ReportStatus::Draft));
        assert_eq!(rows[0].period.active_days, 0);
        assert!(months(&store).unwrap().is_empty());
    }
}
