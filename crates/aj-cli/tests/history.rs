//! End-to-end fork reconciliation with synthetic rollouts and saved report history.

use aj_adapter::FolderSettings;
use aj_core::{scan::ScanOptions, Config};
use aj_ir::AgentId;
use aj_report::{
    manifest::{section_hash, Manifest, ProjectEntry},
    scan::scan,
};
use aj_store::{NewReportVersion, ReportOrigin, Store};
use chrono::Utc;
use std::{fs, path::PathBuf};

const CODEX: &str = include_str!("../../../fixtures/codex/fork.jsonl");
const CLAUDE: &str = include_str!("../../../fixtures/claude/fork.jsonl");

struct Sources(PathBuf, AgentId);

impl Sources {
    fn new(agent: AgentId) -> Self {
        // The clock has microsecond resolution on macOS: parallel tests need a counter too.
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "aj-history-{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            Utc::now().timestamp_nanos_opt().unwrap()
        ));
        fs::create_dir(&root).unwrap();
        Self(root, agent)
    }
    fn write(&self, id: &str, text: &str) {
        let dir = self.0.join(id);
        fs::create_dir_all(&dir).unwrap();
        let name = if self.1 == AgentId::CODEX {
            format!("rollout-2026-04-02T09-00-00-{id}.jsonl")
        } else {
            format!("{id}.jsonl")
        };
        fs::write(dir.join(name), text).unwrap();
    }
    fn scan(&self, store: &mut Store) {
        let adapters = aj_sources::build_adapters(
            &self.0.join("data"),
            &|_| FolderSettings {
                roots: vec![self.0.clone()],
                include_default: false,
            },
            |id| id == &self.1,
        );
        let report = scan(
            store,
            &[adapters[0].as_ref()],
            &Config::default(),
            &Utc,
            &ScanOptions::default(),
        )
        .unwrap();
        assert_eq!(report.files_failed, 0);
    }
}

impl Drop for Sources {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn calls(s: &Store) -> u64 {
    s.stats_token_aggregates(None, None, true)
        .unwrap()
        .iter()
        .map(|r| r.calls)
        .sum()
}
fn session(s: &Store, id: &str) -> i64 {
    s.find_sessions_by_prefix(id).unwrap()[0].id
}
fn slice(s: &Store, id: &str) -> i64 {
    s.slices_for_session(session(s, id)).unwrap()[0].id
}

#[test]
fn rewritten_claude_session_id_needs_matching_messages() {
    let src = Sources::new(AgentId::CLAUDE);
    let mut s = Store::open_in_memory().unwrap();
    src.write("root", CLAUDE);
    std::thread::sleep(std::time::Duration::from_millis(25));
    let copy = CLAUDE.replace("root", "copy");
    src.write(
        "copy",
        &format!(
            "{}{}",
            copy,
            copy.replace("request-a", "request-b")
                .replace("answer-a", "answer-b")
                .replace("msg-a", "msg-b")
                .replace("Draft a plan", "Revise")
        ),
    );
    src.write(
        "different",
        &CLAUDE
            .replace("root", "different")
            .replace("Drafted", "Other"),
    );
    src.scan(&mut s);
    assert_eq!(calls(&s), 3);
    assert_eq!(
        s.all_turns(session(&s, "copy")).unwrap()[0].user_prompt,
        "Revise"
    );
    assert_eq!(s.all_turns(session(&s, "different")).unwrap().len(), 1);
}

fn fork(id: &str, parent: &str, history: &str) -> String {
    let (_, tail) = history.split_once('\n').unwrap();
    format!(
        r#"{{"timestamp":"2026-04-03T12:00:00Z","ordinal":0,"type":"session_meta","payload":{{"id":"{id}","forked_from_id":"{parent}"}}}}
{}"#,
        tail.replace("02T09", "03T12")
    )
}

#[test]
fn snapshot_keeps_the_new_question_and_requires_the_correct_ordinal() {
    let src = Sources::new(AgentId::CODEX);
    let mut s = Store::open_in_memory().unwrap();
    src.write("root", CODEX);
    for (id, end) in [("snapshot", 4), ("unrelated", 3)] {
        let text=fork(id,"root",CODEX).replace("\"forked_from_id\"", &format!(r#""history_base":{{"thread_id":"root","end_ordinal_exclusive":{end}}},"forked_from_id""#)).replace("question-1","next");
        src.write(id, &text);
    }
    src.scan(&mut s);
    assert_eq!(calls(&s), 2);
    for id in ["snapshot", "unrelated"] {
        assert_eq!(s.all_turns(session(&s, id)).unwrap().len(), 1);
    }
    let id = session(&s, "snapshot");
    let sources = s.shared_sources(id).unwrap();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].slice_id, slice(&s, "root"));
    assert_eq!(sources[0].snapshots, [0]);
    assert!(sources[0].turns.is_empty());
    fs::remove_dir_all(src.0.join("root")).unwrap();
    let dir = src.0.join("snapshot");
    let file = fs::read_dir(dir).unwrap().next().unwrap().unwrap().path();
    let original = fs::read_to_string(file).unwrap();
    src.write("snapshot", &original.replacen('{', "{ ", 1));
    src.scan(&mut s);
    assert_eq!(calls(&s), 2);
    src.write(
        "snapshot",
        &original.replace("input_tokens\":20", "input_tokens\":21"),
    );
    src.scan(&mut s);
    assert_eq!(calls(&s), 3);
    assert!(s.shared_sources(id).unwrap().is_empty());
}

#[test]
fn nested_forks_redirect_renamed_sections_and_carry_the_edit_baseline() {
    let src = Sources::new(AgentId::CODEX);
    let mut s = Store::open_in_memory().unwrap();
    let extra = CODEX
        .split_once('\n')
        .unwrap()
        .1
        .replace("-1", "-2")
        .replace("25", "50")
        .replace("Draft a plan", "Revise");
    let middle = fork("middle", "root", CODEX) + &extra;
    let leaf = fork("leaf", "middle", &middle);
    // Discover the leaf first, as if it and its reports predated fork detection.
    src.write("leaf", &leaf);
    src.scan(&mut s);
    let old = slice(&s, "leaf");
    let sid = session(&s, "leaf");
    let project = s.create_project("Renamed", None).unwrap();
    s.assign_manual(sid, Some(project)).unwrap();
    s.set_session_note(sid, Some("Keep")).unwrap();
    let body = format!("- First [#S{old}.T0] and second [#S{old}.T1]\n- Both [#S{old}]");
    let mut manifest = Manifest::default();
    manifest.projects.insert(
        project.to_string(),
        ProjectEntry {
            name: "Before".into(),
            section_hash: section_hash(&body),
            ..Default::default()
        },
    );
    for (origin, suffix) in [
        (ReportOrigin::Generated, ""),
        (ReportOrigin::UserEdit, " edited"),
    ] {
        s.save_report_version(&NewReportVersion {
            report_type: "daily",
            period_key: "2026-04-03",
            project_id: None,
            origin,
            markdown: &format!("## Renamed\n{body}{suffix}"),
            engine: None,
            input_hash: None,
            prompt_id: None,
            prompt_name: None,
            prompt_snapshot: None,
            input_manifest: Some(&manifest.to_json()),
            language: "en",
        })
        .unwrap();
    }
    src.write("root", CODEX);
    src.write("middle", &middle);
    src.scan(&mut s);
    let a = slice(&s, "root");
    let b = slice(&s, "middle");
    let sources = s.shared_sources(sid).unwrap();
    assert_eq!(sources.len(), 2);
    assert!(sources
        .iter()
        .any(|src| src.slice_id == a && src.turns == [0]));
    assert!(sources
        .iter()
        .any(|src| src.slice_id == b && src.turns == [1]));
    assert_ne!(sources[0].session_id, sources[1].session_id);
    let expected = format!("- First [#S{a}.T0] and second [#S{b}.T1]\n- Both [#S{a}][#S{b}]");
    assert_eq!(calls(&s), 2);
    assert_eq!(s.session(sid).unwrap().unwrap().project_id, Some(project));
    assert_eq!(
        s.session(sid).unwrap().unwrap().user_note.as_deref(),
        Some("Keep")
    );
    assert!(s.slices_for_session(sid).unwrap().is_empty());
    let saved = s.citation_sources().unwrap();
    assert_eq!(saved.len(), 2);
    for (id, md, json) in &saved {
        let suffix = if *id == 1 { "" } else { " edited" };
        assert_eq!(*md, format!("## Renamed\n{expected}{suffix}"));
        let m = Manifest::parse(json.as_ref().unwrap()).unwrap();
        assert_eq!(
            m.projects[&project.to_string()].section_hash,
            section_hash(&expected)
        );
    }
    // A later child also replays the root after the middle session has been trimmed.
    src.write("late", &fork("late", "middle", &middle));
    src.scan(&mut s);
    assert_eq!(calls(&s), 2);
    assert_eq!(s.citation_sources().unwrap(), saved);
}

#[test]
fn matching_question_and_counters_do_not_hide_a_different_answer() {
    let src = Sources::new(AgentId::CODEX);
    let mut s = Store::open_in_memory().unwrap();
    src.write("root", CODEX);
    src.write(
        "alternative",
        &fork("alternative", "root", CODEX).replace("Drafted", "Revised"),
    );
    src.scan(&mut s);
    assert_eq!(calls(&s), 2);
    assert_eq!(s.all_turns(session(&s, "alternative")).unwrap().len(), 1);
}

#[test]
fn restored_links_survive_missing_parent_and_expire_on_divergence() {
    for (agent, source, copy) in [
        (AgentId::CLAUDE, CLAUDE, CLAUDE.replace("root", "copy")),
        (AgentId::CODEX, CODEX, fork("copy", "root", CODEX)),
    ] {
        let src = Sources::new(agent);
        let path = src.0.join("journal.sqlite");
        let mut s = Store::open(&path).unwrap();
        src.write("root", source);
        std::thread::sleep(std::time::Duration::from_millis(25));
        src.write("copy", &copy);
        src.scan(&mut s);
        let id = session(&s, "copy");
        assert_eq!(s.shared_sources(id).unwrap()[0].turns, [0]);
        s.set_session_note(id, Some("Keep")).unwrap();
        drop(s);
        rusqlite::Connection::open(&path)
            .unwrap()
            .execute_batch(
                "DROP TRIGGER active_turn_supersedes_copy;
             DROP TRIGGER active_usage_supersedes_copy;
             DROP TABLE shared_history;
             DROP TABLE pending_history;
             PRAGMA user_version=16;",
            )
            .unwrap();
        let up = aj_backup::upgrade(
            &aj_backup::DataFiles {
                dir: &src.0,
                database: "journal.sqlite",
                files: &[],
            },
            &src.0.join("backups"),
            "test",
            Utc::now(),
        )
        .unwrap();
        aj_backup::read_manifest(&up.backup).unwrap();
        let mut s = Store::open(&path).unwrap();
        src.scan(&mut s);
        assert_eq!(s.shared_sources(id).unwrap()[0].turns, [0]);
        fs::remove_dir_all(src.0.join("root")).unwrap();
        src.write("copy", &copy.replacen('{', "{ ", 1));
        src.scan(&mut s);
        assert!(s.all_turns(id).unwrap().is_empty());
        assert_eq!(calls(&s), 1);
        src.write("copy", &copy.replace("Drafted", "A new response"));
        src.scan(&mut s);
        assert_eq!(s.all_turns(id).unwrap().len(), 1);
        assert!(s.shared_sources(id).unwrap().is_empty());
        assert_eq!(
            s.session(id).unwrap().unwrap().user_note.as_deref(),
            Some("Keep")
        );
        s.check_integrity().unwrap();
    }
}

#[test]
fn shared_sources_resolve_original_days_and_current_project() {
    let src = Sources::new(AgentId::CODEX);
    let mut s = Store::open_in_memory().unwrap();
    let second = CODEX
        .split_once('\n')
        .unwrap()
        .1
        .replace("02T09", "04T09")
        .replace("-1", "-2")
        .replace("25", "50")
        .replace("Draft a plan", "Revise");
    let original = CODEX.to_string() + &second;
    src.write("root", &original);
    src.write("copy", &fork("copy", "root", &original));
    src.scan(&mut s);
    let root = session(&s, "root");
    let project = s.create_project("Source", None).unwrap();
    s.assign_manual(root, Some(project)).unwrap();
    s.set_session_ignored(root, true).unwrap();
    let sources = s.shared_sources(session(&s, "copy")).unwrap();
    assert_eq!(sources.len(), 2);
    assert_eq!(sources[0].date, "2026-04-02");
    assert_eq!(sources[1].date, "2026-04-04");
    for (index, source) in sources.iter().enumerate() {
        let target = s.slice(source.slice_id).unwrap().unwrap();
        assert_eq!(target.session_id, root);
        assert_eq!(target.local_date, source.date);
        assert_eq!(source.project_id, Some(project));
        assert_eq!(source.turns, [index as i64]);
        assert_eq!(target.start_turn_index, source.turns[0]);
    }
}

#[test]
fn upgrade_skips_a_verified_fork_whose_parent_was_never_ingested() {
    let src = Sources::new(AgentId::CODEX);
    let path = src.0.join("journal.sqlite");
    // The parent is discovered but older than the backfill range, so it is never stored.
    src.write("root", CODEX);
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(200 * 86_400);
    let parent = fs::read_dir(src.0.join("root"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::File::options()
        .write(true)
        .open(parent)
        .unwrap()
        .set_modified(old)
        .unwrap();
    src.write("copy", &fork("copy", "root", CODEX));
    let scan_recent = |s: &mut Store| {
        let adapters = aj_sources::build_adapters(
            &src.0.join("data"),
            &|_| FolderSettings {
                roots: vec![src.0.clone()],
                include_default: false,
            },
            |id| id == &AgentId::CODEX,
        );
        scan(
            s,
            &[adapters[0].as_ref()],
            &Config::default(),
            &Utc,
            &ScanOptions {
                since_days: Some(90),
            },
        )
        .unwrap()
    };
    let mut s = Store::open(&path).unwrap();
    assert_eq!(scan_recent(&mut s).files_too_old, 1);
    drop(s);
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch(
            "DROP TRIGGER active_turn_supersedes_copy;
             DROP TRIGGER active_usage_supersedes_copy;
             DROP TABLE shared_history;
             DROP TABLE pending_history;
             PRAGMA user_version=16;",
        )
        .unwrap();
    aj_backup::upgrade(
        &aj_backup::DataFiles {
            dir: &src.0,
            database: "journal.sqlite",
            files: &[],
        },
        &src.0.join("backups"),
        "test",
        Utc::now(),
    )
    .unwrap();
    let pending = |path: &PathBuf| -> i64 {
        rusqlite::Connection::open(path)
            .unwrap()
            .query_row("SELECT COUNT(*) FROM pending_history", [], |r| r.get(0))
            .unwrap()
    };
    assert_eq!(pending(&path), 1);
    let mut s = Store::open(&path).unwrap();
    let report = scan_recent(&mut s);
    assert!(report.failures.is_empty(), "{:?}", report.failures);
    assert_eq!(pending(&path), 0);
    let id = session(&s, "copy");
    assert_eq!(s.all_turns(id).unwrap().len(), 1);
    assert!(s.shared_sources(id).unwrap().is_empty());
}
