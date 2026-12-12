use super::*;
use crate::anchors::AnchorCheck;
use crate::engine::testing::MockEngine;
use crate::prompt_library;
use crate::report_io::ReportMode;
use crate::summarize::Budgets;
use aj_core::{slice::reslice_session, Config};
use aj_ir::{AgentId, IrEvent};
use aj_store::NewReportVersion;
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
            origin: aj_store::ReportOrigin::Generated,
            markdown,
            engine: Some("mock"),
            input_hash: None,
            prompt_id: None,
            prompt_name: None,
            prompt_snapshot: None,
            input_manifest: None,
            language: "zh-Hans",
        })
        .unwrap();
}

const STATS: &str = "> \u{6d3b}\u{8dc3} 1 \u{5929} \u{00b7} \u{7ea6} 0.1 \u{5c0f}\u{65f6} \u{00b7} 1 \u{4e2a}\u{4f1a}\u{8bdd}";

fn october(app_line: &str) -> String {
    format!("# 2026-10 \u{00b7} W40 ~ W44\n\n## app\n{STATS}\n- {app_line} [#S1.T0]")
}

fn november(lib_line: &str) -> String {
    format!(
        "# 2026-11 \u{00b7} W45 ~ W48\n\n## app\n{STATS}\n- Shared refresh lock [#S2.T0]\n\n## lib\n{STATS}\n- {lib_line} [#S3.T0]"
    )
}

/// 2026-Q4 owns October (W40..W44), November (W45..W48) and December (W49..W53).
/// `app` has slices in October, November and December; `lib` in November.
/// Monthly reports exist for October and November; December is left unreported.
fn fixture() -> (Store, FixedOffset) {
    let tz = FixedOffset::east_opt(8 * 3600).unwrap();
    let mut store = Store::open_in_memory().unwrap();
    prompt_library::sync_builtins(&mut store).unwrap();
    let app = store.create_project("app", None).unwrap();
    let lib = store.create_project("lib", None).unwrap();

    add_session(
        &mut store,
        &tz,
        "a",
        app,
        &[turn("u1", "2026-10-06T02:00:00Z", "start OAuth refactor")],
    );
    add_session(
        &mut store,
        &tz,
        "b",
        app,
        &[turn("u1", "2026-11-10T02:00:00Z", "finish OAuth lock")],
    );
    add_session(
        &mut store,
        &tz,
        "c",
        lib,
        &[turn("u1", "2026-11-11T03:00:00Z", "bump crates")],
    );
    add_session(
        &mut store,
        &tz,
        "d",
        app,
        &[turn("u1", "2026-12-08T02:00:00Z", "add integration test")],
    );

    save_monthly(&mut store, "2026-10", &october("Started OAuth refactor"));
    save_monthly(&mut store, "2026-11", &november("Updated dependencies"));
    (store, tz)
}

fn opts() -> QuarterlyOptions {
    QuarterlyOptions {
        period: Quarter::parse("2026-Q4").unwrap(),
        project: None,
        prompt: None,
        concurrency: 2,
        dry_run: false,
        budgets: Budgets::default(),
        cancel: None,
        mode: ReportMode::Regenerate,
        now: t("2026-12-31T00:00:00Z"),
        language: &crate::lang::ZH_HANS,
    }
}

fn ctx() -> MaterialContext<'static> {
    static BUDGETS: std::sync::OnceLock<Budgets> = std::sync::OnceLock::new();
    MaterialContext {
        engine_name: "mock",
        budgets: BUDGETS.get_or_init(Budgets::default),
        now: t("2026-12-31T00:00:00Z"),
        language: &crate::lang::ZH_HANS,
    }
}

fn mock() -> MockEngine {
    MockEngine::new(|prompt| {
        Ok(if prompt.contains("## Project: app") {
            "# whatever\n\n## app\n> invented stats\n- OAuth refresh reworked [#S1]\n  - lock shared across clients (10-06\u{ff5e}11-10) [#S2.T0]\n- invented [#S99]".into()
        } else {
            "## lib\n- dependencies kept current [#S3.T0]".into()
        })
    })
}

#[test]
fn consumes_monthly_reports_computes_stats_and_warns_unreported_months() {
    let (mut store, tz) = fixture();
    let engine = mock();
    let r = generate_quarterly(&mut store, &engine, &tz, &opts(), &mut |_| {}).unwrap();

    assert_eq!(engine.call_count(), 2, "one request per project");
    assert_eq!(r.parts_used, 2);
    assert_eq!(r.unreported_parts, vec!["2026-12".to_string()]);
    assert!(r.warnings.contains(&Warning::MonthsWithoutReport {
        months: vec!["2026-12".into()]
    }));
    assert_eq!(
        r.anchors,
        AnchorCheck {
            total: 4,
            invalid: 1
        }
    );
    assert!(
        r.markdown.starts_with(
            "# 2026-Q4 \u{00b7} 2026-10 ~ 2026-12\n\n## app\n> \u{6d3b}\u{8dc3} 3 \u{5929}"
        ),
        "{}",
        r.markdown
    );
    assert!(!r.markdown.contains("invented stats"));
    assert!(!r.markdown.contains("[#S99]"));
    assert!(r.markdown.contains("## lib\n> \u{6d3b}\u{8dc3} 1 \u{5929}"));

    let prompts = engine.prompts.lock().unwrap().clone();
    let app_prompt = prompts
        .iter()
        .find(|p| p.contains("## Project: app"))
        .unwrap();
    assert!(app_prompt.contains("=== 2026-10 ===\n- Started OAuth refactor"));
    assert!(app_prompt.contains("=== 2026-11 ===\n- Shared refresh lock"));
    assert!(!app_prompt.contains("\u{6d3b}\u{8dc3} 1 \u{5929}"));
    assert!(!app_prompt.contains("## Project: lib"));

    let saved = store
        .current_report_version(KIND_QUARTERLY, "2026-Q4", None)
        .unwrap()
        .unwrap();
    assert_eq!(saved.markdown, r.markdown);
}

#[test]
fn update_rewrites_only_projects_whose_monthly_section_changed() {
    let (mut store, tz) = fixture();
    let engine = mock();
    generate_quarterly(&mut store, &engine, &tz, &opts(), &mut |_| {}).unwrap();
    assert!(staleness(&store, opts().period, None).unwrap().is_none());

    save_monthly(
        &mut store,
        "2026-11",
        &november("Updated dependencies and cut a release"),
    );
    let est = estimate_quarterly(&store, &tz, opts().period, None, &ctx()).unwrap();
    assert_eq!(est.parts_reported, 2);
    assert_eq!(est.unreported_parts, vec!["2026-12".to_string()]);
    assert_eq!(est.staleness.unwrap().projects, vec!["lib".to_string()]);

    let mut o = opts();
    o.mode = ReportMode::Update;
    let r = generate_quarterly(&mut store, &engine, &tz, &o, &mut |_| {}).unwrap();
    assert!(r.updated);
    assert_eq!(r.projects_written, vec!["lib".to_string()]);
    assert_eq!(r.sections_kept, 1);
    assert_eq!(engine.call_count(), 3);
    assert!(r.markdown.contains("- OAuth refresh reworked [#S1]"));
    assert!(generate_quarterly(&mut store, &engine, &tz, &o, &mut |_| {}).is_err());
}

#[test]
fn a_quarter_without_monthly_reports_asks_for_them_first() {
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
    let err = generate_quarterly(&mut store, &mock(), &tz, &opts(), &mut |_| {}).unwrap_err();
    assert!(
        err.to_string().contains("2026-10") && err.to_string().contains("monthly"),
        "{err}"
    );
}

#[test]
fn dry_run_shows_each_project_request_and_saves_nothing() {
    let (mut store, tz) = fixture();
    let engine = mock();
    let mut o = opts();
    o.dry_run = true;
    let r = generate_quarterly(&mut store, &engine, &tz, &o, &mut |_| {}).unwrap();
    assert_eq!(engine.call_count(), 0);
    assert_eq!(r.markdown.matches("Material:").count(), 2);
    assert!(store
        .current_report_version(KIND_QUARTERLY, "2026-Q4", None)
        .unwrap()
        .is_none());
}
