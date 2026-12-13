//! Dashboard aggregation tests with synthetic slices, tools and token usage.

use super::*;
use chrono::FixedOffset;

fn utc(s: &str) -> DateTime<Utc> {
    s.parse().unwrap()
}

fn d(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

#[allow(clippy::too_many_arguments)]
fn slice(
    id: i64,
    session_id: i64,
    local_date: &str,
    agent: AgentId,
    project: Option<(i64, &str)>,
    cwd: Option<&str>,
    git_root: Option<&str>,
    turns: u64,
    intervals: Vec<(&str, &str)>,
    files: Vec<&str>,
) -> StatsSliceRow {
    StatsSliceRow {
        slice_id: id,
        session_id,
        local_date: local_date.into(),
        agent,
        project_id: project.map(|(pid, _)| pid),
        project_name: project.map(|(_, name)| name.to_string()),
        detected_cwd: cwd.map(str::to_string),
        git_root: git_root.map(str::to_string),
        turn_count: turns,
        active_intervals: intervals
            .into_iter()
            .map(|(a, b)| (utc(a), utc(b)))
            .collect(),
        files_modified: files.into_iter().map(str::to_string).collect(),
        ignored: false,
    }
}

#[test]
fn deduplicates_parallel_sessions_and_worktree_files() {
    let tz = FixedOffset::east_opt(8 * 3600).unwrap();
    let today = d("2026-11-18");
    let slices = vec![
        // Claude in main repo: 10:00..11:00 UTC+8 (02:00..03:00Z), edits src/a.rs
        slice(
            1,
            10,
            "2026-11-18",
            AgentId::CLAUDE,
            Some((1, "App")),
            Some("/work/app"),
            Some("/work/app"),
            4,
            vec![("2026-11-18T02:00:00Z", "2026-11-18T03:00:00Z")],
            vec!["/work/app/src/a.rs", "/work/app/src/b.rs"],
        ),
        // Codex in worktree: 10:30..11:30 UTC+8 (02:30..03:30Z), also edits src/a.rs
        slice(
            2,
            20,
            "2026-11-18",
            AgentId::CODEX,
            Some((1, "App")),
            Some("/work/app/.claude/worktrees/wt1"),
            Some("/work/app"),
            3,
            vec![("2026-11-18T02:30:00Z", "2026-11-18T03:30:00Z")],
            vec![
                "/work/app/.claude/worktrees/wt1/src/a.rs",
                "/work/app/.claude/worktrees/wt1/src/c.rs",
            ],
        ),
        // Antigravity in a different repo editing a file with the same relative path src/a.rs
        slice(
            3,
            30,
            "2026-11-18",
            AgentId::ANTIGRAVITY,
            Some((2, "Other")),
            Some("/work/other"),
            Some("/work/other"),
            2,
            vec![("2026-11-18T04:00:00Z", "2026-11-18T04:20:00Z")],
            vec!["/work/other/src/a.rs"],
        ),
    ];
    let report = compute_stats(&slices, &[], &[], StatsRange::Days7, today, &tz);
    // 02:00..03:30 (90m) + 04:00..04:20 (20m) = 110m union.
    assert_eq!(report.active_minutes, 110);
    // App has a.rs, b.rs, c.rs (3); Other has /work/other/src/a.rs (1) => 4 distinct files.
    assert_eq!(report.files_changed, 4);
    assert_eq!(report.sessions, 3);
    assert_eq!(report.turns, 9);
    assert_eq!(report.projects[0].name, "App");
    assert_eq!(report.projects[0].active_minutes, 90);
    assert_eq!(report.projects[0].files_changed, 3);
    assert_eq!(report.projects[1].name, "Other");
    assert_eq!(report.projects[1].active_minutes, 20);
    assert_eq!(report.projects[1].files_changed, 1);
    assert_eq!(report.agents.len(), 3);
    let day_bucket = report.trend.last().unwrap();
    assert_eq!(
        day_bucket.segments,
        vec![
            TrendSegment {
                project_id: Some(1),
                name: "App".into(),
                active_minutes: 90,
            },
            TrendSegment {
                project_id: Some(2),
                name: "Other".into(),
                active_minutes: 20,
            },
        ]
    );
}

#[test]
fn computes_streaks_across_today_and_gaps() {
    let dates_a: BTreeSet<NaiveDate> = [
        "2026-11-10",
        "2026-11-11",
        "2026-11-12",
        "2026-11-13",
        "2026-11-16",
        "2026-11-17",
    ]
    .into_iter()
    .map(d)
    .collect();
    // Today (11-18) idle, yesterday (11-17) active -> current streak 2, longest 4.
    assert_eq!(compute_streaks(&dates_a, d("2026-11-18")), (2, 4));
    // Today (11-19) and yesterday (11-18) both idle -> current streak 0, longest 4.
    assert_eq!(compute_streaks(&dates_a, d("2026-11-19")), (0, 4));
    // Today active (11-17) -> current streak 2.
    assert_eq!(compute_streaks(&dates_a, d("2026-11-17")), (2, 4));
}

#[test]
fn trend_zero_fills_days_and_switches_to_weeks_on_long_ranges() {
    let tz = Utc;
    let today = d("2026-11-18");
    let slices = vec![
        slice(
            1,
            1,
            "2026-11-13",
            AgentId::CLAUDE,
            Some((1, "Alpha")),
            None,
            None,
            1,
            vec![("2026-11-13T10:00:00Z", "2026-11-13T10:15:00Z")],
            vec![],
        ),
        slice(
            2,
            2,
            "2026-11-18",
            AgentId::CLAUDE,
            Some((2, "Beta")),
            None,
            None,
            1,
            vec![("2026-11-18T10:00:00Z", "2026-11-18T10:30:00Z")],
            vec![],
        ),
    ];

    let r7 = compute_stats(&slices, &[], &[], StatsRange::Days7, today, &tz);
    assert_eq!(r7.trend_granularity, TrendGranularity::Day);
    assert_eq!(r7.trend.len(), 7);
    assert_eq!(r7.trend[0].key, "2026-11-12");
    assert_eq!(r7.trend[0].active_minutes, 0);
    assert_eq!(r7.trend[1].key, "2026-11-13");
    assert_eq!(r7.trend[1].active_minutes, 15);
    assert_eq!(r7.trend[1].top_project.as_deref(), Some("Alpha"));
    assert_eq!(r7.trend[6].key, "2026-11-18");
    assert_eq!(r7.trend[6].active_minutes, 30);

    let r90 = compute_stats(&slices, &[], &[], StatsRange::Days90, today, &tz);
    assert_eq!(r90.trend_granularity, TrendGranularity::Week);
    assert!(r90
        .trend
        .iter()
        .any(|b| b.key == "2026-W47" && b.active_minutes == 30));

    let long_slices = vec![
        slice(
            1,
            1,
            "2026-10-01",
            AgentId::CLAUDE,
            None,
            None,
            None,
            1,
            vec![("2026-10-01T10:00:00Z", "2026-10-01T10:10:00Z")],
            vec![],
        ),
        slice(
            2,
            2,
            "2026-11-18",
            AgentId::CLAUDE,
            None,
            None,
            None,
            1,
            vec![("2026-11-18T10:00:00Z", "2026-11-18T10:10:00Z")],
            vec![],
        ),
    ];
    let r_all = compute_stats(&long_slices, &[], &[], StatsRange::All, today, &tz);
    assert_eq!(r_all.trend_granularity, TrendGranularity::Week);
    assert_eq!(r_all.since_date.as_deref(), Some("2026-10-01"));
}

#[test]
fn groups_tools_and_splits_hourly_rhythm_in_local_tz() {
    let tz = FixedOffset::east_opt(8 * 3600).unwrap();
    let today = d("2026-11-18");
    // 22:45..23:30 local (14:45..15:30Z), 01:00..01:15 local (17:00..17:15Z),
    // 05:00..05:15 local (21:00..21:15Z) in night window (22..=05); 06:00..06:20 local (22:00..22:20Z) outside.
    let slices = vec![slice(
        1,
        1,
        "2026-11-18",
        AgentId::CLAUDE,
        None,
        None,
        None,
        2,
        vec![
            ("2026-11-18T14:45:00Z", "2026-11-18T15:30:00Z"),
            ("2026-11-17T17:00:00Z", "2026-11-17T17:15:00Z"),
            ("2026-11-17T21:00:00Z", "2026-11-17T21:15:00Z"),
            ("2026-11-17T22:00:00Z", "2026-11-17T22:20:00Z"),
        ],
        vec![],
    )];
    let tools = vec![
        ToolAggregateRow {
            tool_kind: ToolKind::FileEdit,
            calls: 5,
            errors: 0,
            added: 40,
            removed: 12,
        },
        ToolAggregateRow {
            tool_kind: ToolKind::FileWrite,
            calls: 2,
            errors: 0,
            added: 30,
            removed: 0,
        },
        ToolAggregateRow {
            tool_kind: ToolKind::BashCmd,
            calls: 10,
            errors: 2,
            added: 0,
            removed: 0,
        },
        ToolAggregateRow {
            tool_kind: ToolKind::WebSearch,
            calls: 3,
            errors: 0,
            added: 0,
            removed: 0,
        },
    ];

    let r = compute_stats(&slices, &tools, &[], StatsRange::Days7, today, &tz);
    assert_eq!(r.total_tool_calls, 20);
    assert_eq!((r.lines_added, r.lines_removed), (70, 12));
    assert_eq!(r.tools.len(), 5);
    assert_eq!((r.tools[0].key, r.tools[0].calls), ("code", 7));
    assert_eq!(
        (r.tools[1].key, r.tools[1].calls, r.tools[1].errors),
        ("shell", 10, 2)
    );
    assert_eq!((r.tools[3].key, r.tools[3].calls), ("web", 3));

    assert_eq!(r.hourly.len(), 24);
    assert_eq!(r.hourly[22].active_minutes, 15);
    assert_eq!(r.hourly[23].active_minutes, 30);
    assert_eq!(r.hourly[1].active_minutes, 15);
    assert_eq!(r.hourly[5].active_minutes, 15);
    assert_eq!(r.hourly[6].active_minutes, 20);
    assert_eq!(r.peak_hour, Some(23));
    // Night window (22..=05): 15 + 30 + 15 + 15 = 75 min out of 95 total min.
    assert!((r.late_night_pct - (75.0 / 95.0) * 100.0).abs() < 1e-6);
}

#[test]
fn empty_stats_produce_clean_zero_baseline() {
    let r = compute_stats(&[], &[], &[], StatsRange::All, d("2026-11-18"), &Utc);
    assert_eq!(r.active_minutes, 0);
    assert_eq!(r.active_days, 0);
    assert_eq!(r.range_days, 0);
    assert!(r.since_date.is_none());
    assert!(r.trend.is_empty());
    assert!(r.projects.is_empty());
    assert!(r.agents.is_empty());
    assert_eq!(r.tools.len(), 5);
    assert_eq!(r.hourly.len(), 24);
    assert_eq!(r.peak_hour, None);
    assert_eq!(r.late_night_pct, 0.0);
}

#[test]
fn trend_buckets_carry_token_usage() {
    let today = d("2026-11-18");
    let row = |date: &str, input| TokenAggregateRow {
        local_date: date.into(),
        agent: AgentId::CLAUDE,
        model: None,
        calls: 1,
        usage: Usage {
            input_tokens: input,
            ..Usage::default()
        },
    };
    let rows = [
        row("2026-11-17", 10),
        row("2026-11-17", 5),
        row("2026-11-01", 99),
    ];
    let r = compute_stats(&[], &[], &rows, StatsRange::Days7, today, &Utc);
    let by_key: HashMap<&str, u64> = r
        .trend
        .iter()
        .map(|b| (b.key.as_str(), b.tokens.input_tokens))
        .collect();
    assert_eq!(by_key["2026-11-17"], 15);
    assert_eq!(by_key["2026-11-18"], 0);
    // A row outside the range's buckets still counts in the totals the store filtered for.
    assert_eq!(r.tokens.usage.input_tokens, 114);
}
