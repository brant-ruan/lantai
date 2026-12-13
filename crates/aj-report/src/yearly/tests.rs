use super::*;
use crate::engine::testing::MockEngine;
use crate::prompt_library::{self, KIND_MONTHLY};
use crate::summarize::Budgets;
use aj_core::{slice::reslice_session, Config};
use aj_ir::{AgentId, IrEvent};
use chrono::{DateTime, FixedOffset, Utc};

fn t(s: &str) -> DateTime<Utc> {
    s.parse().unwrap()
}

fn turn(id: &str, at: &str, prompt: &str) -> IrEvent {
    IrEvent::TurnStart {
        source_event_id: id.into(),
        timestamp: t(at),
        user_prompt: prompt.into(),
    }
}

fn add_session(store: &mut Store, tz: &FixedOffset, sid: &str, project: i64, events: &[IrEvent]) {
    let id = store
        .ingest(&AgentId::CLAUDE, sid, events)
        .unwrap()
        .session_id;
    store.assign_manual(id, Some(project)).unwrap();
    reslice_session(store, id, &Config::default(), tz).unwrap();
}

fn save_monthly(store: &mut Store, month: &str, markdown: &str) {
    store
        .save_report_version(&NewReportVersion {
            report_type: KIND_MONTHLY,
            period_key: month,
            project_id: None,
            origin: ReportOrigin::Generated,
            markdown,
            engine: Some("mock"),
            input_hash: None,
            prompt_id: None,
            prompt_name: None,
            prompt_snapshot: None,
            input_manifest: None,
            language: "en",
        })
        .unwrap();
}

const STATS: &str = "> 1 active day · ~0.1 h · 1 session";

fn october(app_line: &str) -> String {
    format!("# 2026-10 \u{00b7} W40 ~ W44\n\n## app\n{STATS}\n- {app_line} [#S1.T0]")
}

fn november(lib_line: &str) -> String {
    format!(
        "# 2026-11 \u{00b7} W45 ~ W48\n\n## app\n{STATS}\n- Shared refresh lock [#S2.T0]\n\n## lib\n{STATS}\n- {lib_line} [#S3.T0]\n\n## Unassigned\n{STATS}\n- Odd jobs [#S4.T0]"
    )
}

/// `app` has sessions in October, November and December, `lib` in November. Monthly reports
/// exist for October and November; December is active without one.
fn fixture() -> (Store, FixedOffset, i64, i64) {
    let tz = FixedOffset::east_opt(8 * 3600).unwrap();
    let mut store = Store::open_in_memory().unwrap();
    prompt_library::sync_builtins(&mut store).unwrap();
    let app = store.create_project("app", None).unwrap();
    let lib = store.create_project("lib", None).unwrap();
    for (sid, project, at) in [
        ("a", app, "2026-10-06T02:00:00Z"),
        ("b", app, "2026-11-10T02:00:00Z"),
        ("c", lib, "2026-11-11T03:00:00Z"),
        ("d", app, "2026-12-08T02:00:00Z"),
    ] {
        add_session(&mut store, &tz, sid, project, &[turn("u1", at, "work")]);
    }
    save_monthly(&mut store, "2026-10", &october("Started OAuth refactor"));
    save_monthly(&mut store, "2026-11", &november("Updated dependencies"));
    (store, tz, app, lib)
}

fn opts() -> YearlyOptions {
    YearlyOptions {
        period: Year::new(2026),
        project: None,
        prompt: None,
        concurrency: 2,
        dry_run: false,
        budgets: Budgets::default(),
        cancel: None,
        mode: ReportMode::Regenerate,
        now: t("2026-12-20T00:00:00Z"),
        language: &crate::lang::EN,
    }
}

fn mock(app: i64, lib: i64) -> MockEngine {
    MockEngine::new(move |prompt| {
        Ok(if prompt.contains("new motto") {
            r#"{"motto": "A second floor on a level first."}"#.into()
        } else if prompt.contains("Projects, each reviewed on its own") {
            format!(
                r#"{{
                  "headline": "Login stopped dropping.",
                  "projects": [
                    {{"id": {app}, "level": "key", "essence": "From flaky refresh to one shared lock.", "milestones": [
                      {{"text": "OAuth refresh reworked", "anchors": ["M2026-10.P{app}", "M2026-11.P{app}"]}},
                      {{"text": "Invented", "anchors": ["M2026-12.P{app}"]}}]}},
                    {{"id": {lib}, "level": "other", "line": {{"text": "Dependencies kept current", "anchors": ["M2026-11.P{lib}"]}}}}
                  ],
                  "achievements": [{{"level": "milestone", "text": "Login no longer drops", "anchors": ["M2026-11.P{app}"]}}],
                  "chapters": [
                    {{"name": "Untangling", "from": "2026-10", "to": "2026-11", "text": "The refresh was reworked.", "anchors": ["M2026-11.P{app}"]}},
                    {{"name": "Overlapping", "from": "2026-11", "to": "2026-12", "text": "Dropped."}}
                  ],
                  "foundations": [{{"name": "Shared lock", "text": "clients refresh once", "anchors": ["M2026-11.P{app}"]}}],
                  "closing": "A year of steady ground.",
                  "motto": "Level floors first."
                }}"#
            )
        } else if prompt.contains("Project: app") {
            r#"{"level": "key", "reason": "most time", "summary": "OAuth",
                "items": [{"level": "milestone", "text": "OAuth refresh reworked", "months": ["2026-10", "2026-11"]}]}"#
                .into()
        } else {
            r#"{"level": "other", "summary": "deps", "items": []}"#.into()
        })
    })
}

#[test]
fn reviews_each_project_then_writes_the_year_and_checks_it() {
    let (mut store, tz, app, lib) = fixture();
    let engine = mock(app, lib);
    let r = generate_yearly(&mut store, &engine, &tz, &opts(), &mut |_| {}).unwrap();

    assert_eq!(engine.call_count(), 3, "one request per project, plus one");
    assert_eq!(r.months_used, 2);
    assert_eq!(r.unreported_months, vec!["2026-12".to_string()]);
    assert!(r.warnings.contains(&Warning::MonthsWithoutReport {
        months: vec!["2026-12".into()]
    }));
    let md = &r.markdown;
    assert!(md.starts_with("# 2026 · Year in review\n> "), "{md}");
    assert!(
        md.contains("\nLogin stopped dropping.\n\n## Achievements\n"),
        "{md}"
    );
    assert!(md.contains(&format!(
        "- [milestone] Login no longer drops (Nov) [#M2026-11.P{app}]"
    )));
    // A chapter that overlaps an earlier one is dropped.
    assert!(
        md.contains(&format!(
            "## Chapters\n- **Untangling** (Oct–Nov): The refresh was reworked. [#M2026-11.P{app}]\n\n"
        )),
        "{md}"
    );
    // A key project gets the program's stats line and its essence; anchors to months without
    // a section go.
    assert!(md.contains("## app\n> "), "{md}");
    assert!(
        md.contains("\nFrom flaky refresh to one shared lock.\n- [milestone] OAuth"),
        "{md}"
    );
    assert!(md.contains(&format!(
        "- [milestone] OAuth refresh reworked (Oct–Nov) [#M2026-10.P{app}] [#M2026-11.P{app}]"
    )));
    assert!(md.contains("- [milestone] Invented\n"));
    assert!(md.contains(&format!(
        "## lib\n- Dependencies kept current (Nov) [#M2026-11.P{lib}]"
    )));
    assert!(md.ends_with("A year of steady ground.\n\n> Level floors first.\n"));
    assert_eq!(r.anchors.invalid, 1);

    // Unassigned work is not sent; each project sees only its own sections.
    let prompts = engine.prompts.lock().unwrap().clone();
    assert!(prompts.iter().all(|p| !p.contains("Odd jobs")));
    let app_prompt = prompts.iter().find(|p| p.contains("Project: app")).unwrap();
    assert!(app_prompt.contains("=== 2026-10 ===\n- Started OAuth refactor"));
    assert!(!app_prompt.contains("Updated dependencies"));
    assert!(
        !app_prompt.contains("1 active day"),
        "stats lines are not material"
    );
    let year_prompt = prompts
        .iter()
        .find(|p| p.contains("Projects, each reviewed"))
        .unwrap();
    assert!(year_prompt.contains("- 2026-12: active, no monthly report"));
    assert!(year_prompt.contains(&format!("[#M2026-10.P{app}]")));

    let saved = store
        .current_report_version(KIND_YEARLY, "2026", None)
        .unwrap()
        .unwrap();
    assert_eq!(&saved.markdown, md);
    let m = YearlyManifest::parse(saved.input_manifest.as_deref().unwrap()).unwrap();
    assert_eq!(m.reviews[&app.to_string()].level, "key");
    assert_eq!(m.reviews[&lib.to_string()].level, "other");
    let read_back = read(md, "en").unwrap();
    assert_eq!(read_back.projects.len(), 2);
    assert!(read_back.projects[0].key && !read_back.projects[1].key);
    assert_eq!(read_back.headline, "Login stopped dropping.");
    assert_eq!(
        (read_back.chapters[0].from, read_back.chapters[0].to),
        (10, 11)
    );
    assert_eq!(
        read_back.projects[0].essence,
        "From flaky refresh to one shared lock."
    );
    // Inside a project's own section a reference is the month alone; elsewhere it names the
    // project.
    let names = store.project_names().unwrap();
    let copied = copy_text(md, &names);
    assert!(copied.contains("(Oct–Nov) [2026-10] [2026-11]"), "{copied}");
    assert!(
        copied.contains("Login no longer drops (Nov) [2026-11 · app]"),
        "{copied}"
    );
    assert!(!copied.contains("[#M"), "{copied}");
}

#[test]
fn update_reviews_only_changed_projects_and_always_writes_the_year() {
    let (mut store, tz, app, lib) = fixture();
    let engine = mock(app, lib);
    generate_yearly(&mut store, &engine, &tz, &opts(), &mut |_| {}).unwrap();
    assert!(staleness(&store, Year::new(2026)).unwrap().is_none());

    save_monthly(
        &mut store,
        "2026-11",
        &november("Updated dependencies and cut a release"),
    );
    let est = estimate_yearly(&store, &tz, Year::new(2026), opts().now).unwrap();
    assert_eq!(est.projects, 2);
    assert_eq!(
        est.months_reported,
        vec!["2026-10".to_string(), "2026-11".to_string()]
    );
    assert_eq!(est.staleness.unwrap().projects, vec!["lib".to_string()]);
    assert_eq!(est.update_requests, Some(2));

    let mut o = opts();
    o.mode = ReportMode::Update;
    let r = generate_yearly(&mut store, &engine, &tz, &o, &mut |_| {}).unwrap();
    assert!(r.updated);
    assert_eq!(r.projects_reviewed, vec!["lib".to_string()]);
    assert_eq!(r.reviews_kept, 1);
    assert_eq!(engine.call_count(), 5);
    assert!(generate_yearly(&mut store, &engine, &tz, &o, &mut |_| {}).is_err());
}

#[test]
fn another_motto_changes_only_the_motto() {
    let (mut store, tz, app, lib) = fixture();
    let engine = mock(app, lib);
    let first = generate_yearly(&mut store, &engine, &tz, &opts(), &mut |_| {}).unwrap();
    let r = another_motto(&mut store, &engine, Year::new(2026), None, &mut |_| {}).unwrap();
    assert_eq!(engine.call_count(), 4);
    assert_eq!(r.motto, "A second floor on a level first.");
    assert_eq!(
        r.markdown,
        first
            .markdown
            .replace("Level floors first.", "A second floor on a level first.")
    );
    let prompt = engine.prompts.lock().unwrap().last().unwrap().clone();
    assert!(prompt.contains("- Level floors first.\n"));
    assert!(!prompt.contains("[#M2026"), "anchors are not sent");
    // The manifest is inherited, so the review is still current.
    assert!(staleness(&store, Year::new(2026)).unwrap().is_none());
    // Asking again lists every earlier motto, oldest first and each once, not only the last.
    another_motto(&mut store, &engine, Year::new(2026), None, &mut |_| {}).unwrap();
    let prompt = engine.prompts.lock().unwrap().last().unwrap().clone();
    assert!(prompt.contains("- Level floors first.\n- A second floor on a level first.\n\n"));
}

#[test]
fn a_year_without_monthly_reports_asks_for_them_first() {
    let tz = FixedOffset::east_opt(8 * 3600).unwrap();
    let mut store = Store::open_in_memory().unwrap();
    prompt_library::sync_builtins(&mut store).unwrap();
    let app = store.create_project("app", None).unwrap();
    add_session(
        &mut store,
        &tz,
        "a",
        app,
        &[turn("u1", "2026-10-06T02:00:00Z", "start")],
    );
    let err = generate_yearly(&mut store, &mock(app, 0), &tz, &opts(), &mut |_| {}).unwrap_err();
    assert!(err.to_string().contains("2026-10"), "{err}");
}

#[test]
fn dry_run_shows_the_requests_and_saves_nothing() {
    let (mut store, tz, app, lib) = fixture();
    let engine = mock(app, lib);
    let mut o = opts();
    o.dry_run = true;
    let r = generate_yearly(&mut store, &engine, &tz, &o, &mut |_| {}).unwrap();
    assert_eq!(engine.call_count(), 0);
    assert_eq!(
        r.markdown
            .matches("Signals (computed by the program)")
            .count(),
        2
    );
    assert!(r.markdown.contains("Step 2"));
    assert!(store
        .current_report_version(KIND_YEARLY, "2026", None)
        .unwrap()
        .is_none());
}

#[test]
fn a_month_without_a_week_of_its_own_is_not_missing_a_report() {
    // 30 June 2026 is in 2026-W27, whose Thursday is 2 July: that work goes into July's
    // monthly report, and June has nothing a report could be written from.
    let (mut store, tz, app, _) = fixture();
    add_session(
        &mut store,
        &tz,
        "e",
        app,
        &[turn("u1", "2026-06-30T02:00:00Z", "late June")],
    );
    let est = estimate_yearly(&store, &tz, Year::new(2026), opts().now).unwrap();
    assert_eq!(est.unreported_months, ["2026-07", "2026-12"]);
}
