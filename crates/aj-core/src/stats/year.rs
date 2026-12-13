//! The year in numbers: one calendar year's activity for the year in review, computed from
//! stored data without a model (`docs/SPEC.md`, "Year in review"). Only slices that take part
//! in reports count. [`compute_year_stats`] is pure; [`load_year_stats`] reads the store.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use aj_ir::{AgentId, ToolKind};
use aj_store::{ProjectToolAggregateRow, StatsSliceRow, Store, TokenAggregateRow};
use anyhow::Result;
use chrono::{DateTime, Datelike, Duration, NaiveDate, TimeZone, Utc};

use super::tokens::{compute_token_stats, TokenStats};
use super::{
    build_agents, build_tools, canonical_files, compute_hourly_rhythm, pct,
    sum_daily_union_minutes, AgentAcc, AgentStat, IntervalsByDay, ToolCategoryStat,
};

/// How many projects get their own colour in the months chart; the rest are "other".
const TOP_PROJECTS: usize = 4;

#[derive(Debug, Clone, PartialEq)]
pub struct YearStats {
    pub year: i32,
    /// The year's first day with an included slice: agents delete old sessions, so the data
    /// often starts after 1 January.
    pub data_since: Option<NaiveDate>,
    /// Today, for the current year; `None` for a year that has ended.
    pub as_of: Option<NaiveDate>,
    pub active_minutes: i64,
    pub active_days: u64,
    pub sessions: u64,
    pub turns: u64,
    pub files_changed: u64,
    pub lines_added: u64,
    pub lines_removed: u64,
    /// Projects with activity this year (unassigned work is not a project).
    pub projects_active: u64,
    /// Projects created this year, whether or not they had activity.
    pub projects_created: u64,
    /// Active minutes per active day, oldest first.
    pub days: Vec<(NaiveDate, i64)>,
    pub longest_run: Option<YearRun>,
    pub busiest_day: Option<(NaiveDate, i64)>,
    /// Active minutes in each local hour of the day, 0 to 23.
    pub hours: Vec<i64>,
    /// The hour with the most active time.
    pub peak_hour: Option<u8>,
    /// Share of active time between 22:00 and 06:00.
    pub late_night_pct: f64,
    /// Active minutes per weekday, Monday first.
    pub weekdays: Vec<i64>,
    /// The projects the months chart names, largest first (at most four).
    pub top_projects: Vec<(i64, String)>,
    /// January to December.
    pub months: Vec<YearMonth>,
    /// Projects with activity, largest first.
    pub projects: Vec<YearProject>,
    pub agents: Vec<AgentStat>,
    pub total_tool_calls: u64,
    pub tools: Vec<ToolCategoryStat>,
    pub tokens: TokenStats,
    /// Distinct named models that used tokens.
    pub models_used: u64,
}

/// The longest run of consecutive active days within the year.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YearRun {
    pub days: u64,
    pub start: NaiveDate,
    pub end: NaiveDate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YearMonth {
    /// 1 to 12.
    pub month: u32,
    pub active_minutes: i64,
    /// Minutes of each of `YearStats::top_projects`, in its order.
    pub top_minutes: Vec<i64>,
    /// Minutes of every other project and of unassigned work.
    pub other_minutes: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct YearProject {
    pub project_id: i64,
    pub name: String,
    pub active_minutes: i64,
    /// Share of the year's project time.
    pub share_pct: f64,
    pub active_days: u64,
    pub sessions: u64,
    pub lines_added: u64,
    pub lines_removed: u64,
    pub first_date: NaiveDate,
    pub last_date: NaiveDate,
    /// The months (1 to 12) with activity.
    pub months: Vec<u32>,
    /// Active minutes in each month, January to December.
    pub month_minutes: Vec<i64>,
}

/// Years with at least one included slice, oldest first, from the store's active dates.
pub fn years_offered(active_dates: &[String]) -> Vec<i32> {
    let years: BTreeSet<i32> = active_dates
        .iter()
        .filter_map(|d| d.parse::<NaiveDate>().ok())
        .map(|d| d.year())
        .collect();
    years.into_iter().collect()
}

/// The year the page opens on: the current one, except in January, when it is the year just
/// ended. When that year has no data, the latest year that has.
pub fn default_year(today: NaiveDate, offered: &[i32]) -> i32 {
    let wanted = if today.month() == 1 {
        today.year() - 1
    } else {
        today.year()
    };
    if offered.is_empty() || offered.contains(&wanted) {
        wanted
    } else {
        offered
            .iter()
            .copied()
            .filter(|&y| y <= wanted)
            .max()
            .unwrap_or(wanted)
    }
}

/// Load the numbers of `year`.
pub fn load_year_stats<Tz: TimeZone>(
    store: &Store,
    year: i32,
    today: NaiveDate,
    tz: &Tz,
) -> Result<YearStats> {
    let (first, last) = (format!("{year}-01-01"), format!("{year}-12-31"));
    let slices = store.stats_slices(Some(&first), Some(&last), false)?;
    let tools = store.stats_project_tool_aggregates(&first, &last)?;
    let tokens = store.stats_token_aggregates(Some(&first), Some(&last), false)?;
    let created = store.project_created_at()?;
    let projects_created = created
        .iter()
        .filter(|(_, at)| local_year(*at, tz) == year)
        .count() as u64;
    Ok(compute_year_stats(
        year,
        today,
        tz,
        &slices,
        &tools,
        &tokens,
        projects_created,
    ))
}

fn local_year<Tz: TimeZone>(at: DateTime<Utc>, tz: &Tz) -> i32 {
    at.with_timezone(tz).year()
}

#[derive(Default)]
struct ProjectAcc {
    name: String,
    by_day: IntervalsByDay,
    sessions: BTreeSet<i64>,
}

/// Compute the year's numbers from rows already limited to the year; `tz` places active time
/// in the hours of the local day.
pub fn compute_year_stats<Tz: TimeZone>(
    year: i32,
    today: NaiveDate,
    tz: &Tz,
    slices: &[StatsSliceRow],
    tools: &[ProjectToolAggregateRow],
    token_rows: &[TokenAggregateRow],
    projects_created: u64,
) -> YearStats {
    let mut all_by_day: IntervalsByDay = BTreeMap::new();
    let mut sessions: BTreeSet<i64> = BTreeSet::new();
    let mut files: BTreeSet<String> = BTreeSet::new();
    let mut turns = 0u64;
    // Unassigned work counts in the totals and the months chart, but is not a project.
    let mut unassigned_by_day: IntervalsByDay = BTreeMap::new();
    let mut project_accs: HashMap<i64, ProjectAcc> = HashMap::new();
    let mut agent_accs: HashMap<AgentId, AgentAcc> = HashMap::new();

    for s in slices {
        let Ok(date) = s.local_date.parse::<NaiveDate>() else {
            continue;
        };
        if date.year() != year {
            continue;
        }
        let slice_files = canonical_files(s);
        turns += s.turn_count;
        sessions.insert(s.session_id);
        files.extend(slice_files.iter().cloned());
        let intervals = s.active_intervals.iter().copied();
        all_by_day
            .entry(date)
            .or_default()
            .extend(intervals.clone());
        match s.project_id {
            Some(id) => {
                let acc = project_accs.entry(id).or_insert_with(|| ProjectAcc {
                    name: s.project_name.clone().unwrap_or_default(),
                    ..Default::default()
                });
                acc.by_day
                    .entry(date)
                    .or_default()
                    .extend(intervals.clone());
                acc.sessions.insert(s.session_id);
            }
            None => unassigned_by_day
                .entry(date)
                .or_default()
                .extend(intervals.clone()),
        }
        let agent = agent_accs.entry(s.agent.clone()).or_default();
        agent.by_day.entry(date).or_default().extend(intervals);
        agent.sessions.insert(s.session_id);
        agent.turns += s.turn_count;
        agent.files.extend(slice_files);
    }

    let days: Vec<(NaiveDate, i64)> = all_by_day
        .iter()
        .map(|(d, iv)| (*d, crate::slice::union_minutes(iv.clone())))
        .collect();
    let active_minutes = days.iter().map(|(_, m)| m).sum();
    let busiest_day = days
        .iter()
        .copied()
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)));
    let all_intervals: Vec<_> = all_by_day.values().flatten().copied().collect();
    let (hourly, peak_hour, late_night_pct) = compute_hourly_rhythm(&all_intervals, tz);
    let mut weekdays = vec![0i64; 7];
    for (d, m) in &days {
        weekdays[d.weekday().num_days_from_monday() as usize] += m;
    }

    let mut lines: HashMap<i64, (u64, u64)> = HashMap::new();
    for row in tools {
        let edits = matches!(
            row.tools.tool_kind,
            ToolKind::FileEdit | ToolKind::FileWrite
        );
        if let (Some(id), true) = (row.project_id, edits) {
            let e = lines.entry(id).or_default();
            e.0 += row.tools.added;
            e.1 += row.tools.removed;
        }
    }
    let all_tools: Vec<_> = tools.iter().map(|r| r.tools.clone()).collect();
    let (total_tool_calls, lines_added, lines_removed, tool_cats) = build_tools(&all_tools);

    let projects = build_projects(year, project_accs, &lines);
    let top_projects: Vec<(i64, String)> = projects
        .iter()
        .take(TOP_PROJECTS)
        .map(|p| (p.project_id, p.name.clone()))
        .collect();
    let months = build_months(
        year,
        &all_by_day,
        &projects_by_day(&projects, slices, year),
        &top_projects,
    );

    let tokens = compute_token_stats(token_rows);
    let models_used = tokens
        .models
        .iter()
        .filter_map(|m| m.model.as_deref())
        .collect::<BTreeSet<_>>()
        .len() as u64;

    YearStats {
        year,
        data_since: days.first().map(|(d, _)| *d),
        as_of: (today.year() == year).then_some(today),
        active_minutes,
        active_days: days.len() as u64,
        sessions: sessions.len() as u64,
        turns,
        files_changed: files.len() as u64,
        lines_added,
        lines_removed,
        projects_active: projects.len() as u64,
        projects_created,
        longest_run: longest_run(&days),
        busiest_day,
        hours: hourly.iter().map(|b| b.active_minutes).collect(),
        peak_hour,
        late_night_pct,
        weekdays,
        days,
        top_projects,
        months,
        projects,
        agents: build_agents(agent_accs),
        total_tool_calls,
        tools: tool_cats,
        tokens,
        models_used,
    }
}

fn build_projects(
    year: i32,
    accs: HashMap<i64, ProjectAcc>,
    lines: &HashMap<i64, (u64, u64)>,
) -> Vec<YearProject> {
    let mut rows: Vec<YearProject> = accs
        .into_iter()
        .filter_map(|(project_id, acc)| {
            let first_date = *acc.by_day.keys().next()?;
            let last_date = *acc.by_day.keys().next_back()?;
            let months: BTreeSet<u32> = acc.by_day.keys().map(|d| d.month()).collect();
            let (lines_added, lines_removed) = lines.get(&project_id).copied().unwrap_or_default();
            let month_minutes = (1..=12)
                .map(|month| minutes_in_month(&acc.by_day, year, month))
                .collect();
            Some(YearProject {
                project_id,
                month_minutes,
                active_minutes: sum_daily_union_minutes(&acc.by_day),
                share_pct: 0.0,
                active_days: acc.by_day.len() as u64,
                sessions: acc.sessions.len() as u64,
                lines_added,
                lines_removed,
                first_date,
                last_date,
                months: months.into_iter().collect(),
                name: acc.name,
            })
        })
        .collect();
    let total: i64 = rows.iter().map(|p| p.active_minutes).sum();
    for p in &mut rows {
        p.share_pct = pct(p.active_minutes as f64, total as f64);
    }
    rows.sort_by(|a, b| {
        b.active_minutes
            .cmp(&a.active_minutes)
            .then_with(|| b.sessions.cmp(&a.sessions))
            .then_with(|| a.name.cmp(&b.name))
    });
    rows
}

/// Each named project's intervals by day, for the months chart.
fn projects_by_day(
    projects: &[YearProject],
    slices: &[StatsSliceRow],
    year: i32,
) -> HashMap<i64, IntervalsByDay> {
    let wanted: BTreeSet<i64> = projects
        .iter()
        .take(TOP_PROJECTS)
        .map(|p| p.project_id)
        .collect();
    let mut out: HashMap<i64, IntervalsByDay> = HashMap::new();
    for s in slices {
        let (Some(id), Ok(date)) = (s.project_id, s.local_date.parse::<NaiveDate>()) else {
            continue;
        };
        if date.year() == year && wanted.contains(&id) {
            out.entry(id)
                .or_default()
                .entry(date)
                .or_default()
                .extend(s.active_intervals.iter().copied());
        }
    }
    out
}

/// Union minutes of the days of `by_day` in one month of `year`.
fn minutes_in_month(by_day: &IntervalsByDay, year: i32, month: u32) -> i64 {
    let part: IntervalsByDay = by_day
        .iter()
        .filter(|(d, _)| d.year() == year && d.month() == month)
        .map(|(d, iv)| (*d, iv.clone()))
        .collect();
    sum_daily_union_minutes(&part)
}

fn build_months(
    year: i32,
    all_by_day: &IntervalsByDay,
    top_by_day: &HashMap<i64, IntervalsByDay>,
    top_projects: &[(i64, String)],
) -> Vec<YearMonth> {
    let in_month = |by_day: &IntervalsByDay, month: u32| minutes_in_month(by_day, year, month);
    (1..=12)
        .map(|month| {
            let active_minutes = in_month(all_by_day, month);
            let top_minutes: Vec<i64> = top_projects
                .iter()
                .map(|(id, _)| top_by_day.get(id).map_or(0, |d| in_month(d, month)))
                .collect();
            // Parallel sessions of two projects count once in the total, so "other" is what
            // remains and never goes below zero.
            let other_minutes = (active_minutes - top_minutes.iter().sum::<i64>()).max(0);
            YearMonth {
                month,
                active_minutes,
                top_minutes,
                other_minutes,
            }
        })
        .collect()
}

fn longest_run(days: &[(NaiveDate, i64)]) -> Option<YearRun> {
    let mut best: Option<YearRun> = None;
    let mut start = None::<NaiveDate>;
    let mut prev = None::<NaiveDate>;
    for &(d, _) in days {
        if prev.is_none_or(|p| d != p + Duration::days(1)) {
            start = Some(d);
        }
        prev = Some(d);
        let s = start.unwrap_or(d);
        let len = (d - s).num_days() as u64 + 1;
        if best.as_ref().is_none_or(|b| len > b.days) {
            best = Some(YearRun {
                days: len,
                start: s,
                end: d,
            });
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use aj_ir::Usage;
    use aj_store::ToolAggregateRow;

    fn t(s: &str) -> DateTime<Utc> {
        s.parse().unwrap()
    }

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    fn slice(
        id: i64,
        session: i64,
        date: &str,
        project: Option<(i64, &str)>,
        from: &str,
        to: &str,
    ) -> StatsSliceRow {
        StatsSliceRow {
            slice_id: id,
            session_id: session,
            local_date: date.into(),
            agent: AgentId::CLAUDE,
            project_id: project.map(|p| p.0),
            project_name: project.map(|p| p.1.to_string()),
            detected_cwd: Some("/repo".into()),
            git_root: Some("/repo".into()),
            turn_count: 3,
            active_intervals: vec![(t(from), t(to))],
            files_modified: vec![format!("/repo/{id}.rs")],
            ignored: false,
        }
    }

    fn edits(project: Option<i64>, added: u64, removed: u64) -> ProjectToolAggregateRow {
        ProjectToolAggregateRow {
            project_id: project,
            tools: ToolAggregateRow {
                tool_kind: ToolKind::FileEdit,
                calls: 2,
                errors: 0,
                added,
                removed,
            },
        }
    }

    #[test]
    fn year_numbers_count_union_time_runs_months_and_projects() {
        let a = Some((1, "Alpha"));
        let b = Some((2, "Beta"));
        let slices = vec![
            // Parallel sessions on 03-01 count once: 60 minutes, not 90.
            slice(
                1,
                10,
                "2026-03-01",
                a,
                "2026-03-01T09:00:00Z",
                "2026-03-01T10:00:00Z",
            ),
            slice(
                2,
                11,
                "2026-03-01",
                b,
                "2026-03-01T09:30:00Z",
                "2026-03-01T10:00:00Z",
            ),
            slice(
                3,
                10,
                "2026-03-02",
                a,
                "2026-03-02T09:00:00Z",
                "2026-03-02T09:20:00Z",
            ),
            slice(
                4,
                12,
                "2026-03-03",
                None,
                "2026-03-03T09:00:00Z",
                "2026-03-03T09:10:00Z",
            ),
            slice(
                5,
                13,
                "2026-07-10",
                b,
                "2026-07-10T09:00:00Z",
                "2026-07-10T11:00:00Z",
            ),
            // Another year is ignored even if a row slips in.
            slice(
                6,
                14,
                "2025-12-31",
                a,
                "2025-12-31T09:00:00Z",
                "2025-12-31T10:00:00Z",
            ),
        ];
        let tools = vec![
            edits(Some(1), 40, 5),
            edits(Some(2), 10, 1),
            edits(None, 3, 0),
        ];
        let y = compute_year_stats(2026, d("2026-12-12"), &Utc, &slices, &tools, &[], 2);

        assert_eq!(y.data_since, Some(d("2026-03-01")));
        assert_eq!(y.as_of, Some(d("2026-12-12")));
        assert_eq!(y.active_minutes, 60 + 20 + 10 + 120);
        assert_eq!(y.active_days, 4);
        assert_eq!(y.sessions, 4);
        assert_eq!(y.turns, 15);
        assert_eq!((y.lines_added, y.lines_removed), (53, 6));
        assert_eq!((y.projects_active, y.projects_created), (2, 2));
        assert_eq!(
            y.longest_run,
            Some(YearRun {
                days: 3,
                start: d("2026-03-01"),
                end: d("2026-03-03")
            })
        );
        assert_eq!(y.busiest_day, Some((d("2026-07-10"), 120)));

        let names: Vec<_> = y.projects.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Beta", "Alpha"]);
        let beta = &y.projects[0];
        assert_eq!(
            (beta.active_minutes, beta.active_days, beta.sessions),
            (150, 2, 2)
        );
        assert_eq!((beta.lines_added, beta.lines_removed), (10, 1));
        assert_eq!(beta.months, [3, 7]);
        assert_eq!(
            (beta.first_date, beta.last_date),
            (d("2026-03-01"), d("2026-07-10"))
        );

        let march = &y.months[2];
        assert_eq!(march.active_minutes, 90);
        // Beta 30, Alpha 60 + 20; the union keeps the total at 90, so "other" is what is left.
        assert_eq!(march.top_minutes, [30, 80]);
        assert_eq!(march.other_minutes, 0);
        assert_eq!(y.months[6].top_minutes, [120, 0]);
        assert_eq!(y.months.len(), 12);

        // Every interval falls in the 09:00 and 10:00 hours (UTC here).
        assert_eq!(y.hours.len(), 24);
        assert_eq!(y.hours[9], 60 + 20 + 10 + 60);
        assert_eq!(y.hours[10], 60);
        assert_eq!(y.peak_hour, Some(9));
        assert_eq!(y.late_night_pct, 0.0);
        // 03-01 is a Sunday, 03-02 a Monday, 03-03 a Tuesday, 07-10 a Friday.
        assert_eq!(y.weekdays, [20, 10, 0, 0, 120, 0, 60]);
        assert_eq!(beta.month_minutes[2], 30);
        assert_eq!(beta.month_minutes[6], 120);
        assert_eq!(beta.month_minutes.iter().sum::<i64>(), 150);
    }

    #[test]
    fn an_ended_year_has_no_as_of_and_tokens_count_named_models() {
        let tokens = vec![
            TokenAggregateRow {
                local_date: "2025-05-01".into(),
                agent: AgentId::CLAUDE,
                model: Some("m1".into()),
                calls: 1,
                usage: Usage {
                    input_tokens: 10,
                    output_tokens: 5,
                    cache_read_tokens: 0,
                    cache_write_tokens: 0,
                },
            },
            TokenAggregateRow {
                local_date: "2025-05-02".into(),
                agent: AgentId::CODEX,
                model: None,
                calls: 1,
                usage: Usage {
                    input_tokens: 1,
                    output_tokens: 1,
                    cache_read_tokens: 0,
                    cache_write_tokens: 0,
                },
            },
        ];
        let y = compute_year_stats(2025, d("2026-01-05"), &Utc, &[], &[], &tokens, 0);
        assert_eq!(y.as_of, None);
        assert_eq!(y.data_since, None);
        assert_eq!(y.models_used, 1);
        assert_eq!(y.tokens.usage.total(), 17);
        assert!(y.longest_run.is_none());
    }

    #[test]
    fn default_year_is_last_year_in_january_and_falls_back_to_data() {
        let offered = years_offered(&[
            "2025-03-01".into(),
            "2026-02-01".into(),
            "2026-05-01".into(),
        ]);
        assert_eq!(offered, [2025, 2026]);
        assert_eq!(default_year(d("2026-12-12"), &offered), 2026);
        assert_eq!(default_year(d("2026-01-12"), &offered), 2025);
        assert_eq!(default_year(d("2027-03-01"), &offered), 2026);
        assert_eq!(default_year(d("2027-03-01"), &[]), 2027);
    }
}
