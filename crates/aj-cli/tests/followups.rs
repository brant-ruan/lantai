//! Exercise an upgrade and a repeated scan through the CLI with a synthetic, isolated source.

use aj_report::{lang, material, Budgets};
use aj_store::Store;
use chrono::Utc;
use rusqlite::Connection;
use std::{fs, path::Path, process::Command};

const HISTORY: &str = include_str!("../../../fixtures/claude/followups.jsonl");

fn aj(root: &Path, args: &[&str]) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_aj"));
    for key in ["CODEX", "ANTIGRAVITY", "DSH", "WORKBUDDY", "OPENCODE"] {
        command.env(format!("AJ_{key}_ROOT"), root.join("empty"));
    }
    let output = command
        .env("AJ_DATA_DIR", root.join("data"))
        .env("AJ_KEYSTORE", "file")
        .env("AJ_CLAUDE_ROOT", root.join("source"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn hashes(path: &Path) -> Vec<(String, String)> {
    let store = Store::open(path).unwrap();
    lang::LANGUAGES
        .iter()
        .map(|language| {
            let ctx = material::MaterialContext {
                engine_name: "test",
                language,
                budgets: &Budgets::default(),
                now: Utc::now(),
            };
            let m = material::build_one(
                &store,
                &Utc,
                store.slice(1).unwrap().unwrap(),
                store.session(1).unwrap().unwrap(),
                &[],
                &ctx,
            )
            .unwrap()
            .unwrap();
            (m.hash, m.content_hash)
        })
        .collect()
}

#[test]
fn migrate_recover_retry_and_append() {
    let dir = std::env::temp_dir().join(format!(
        "lantai-followups-{}-{}",
        std::process::id(),
        Utc::now().timestamp_micros()
    ));
    let root = dir.as_path();
    fs::create_dir(root).unwrap();
    fs::create_dir_all(root.join("source/demo")).unwrap();
    let file = root.join("source/demo/sample.jsonl");
    let db = root.join("data/journal.sqlite");
    let history = HISTORY;
    fs::write(&file, history).unwrap();
    aj(root, &["scan"]);
    let expected = aj(root, &["show", "sample", "--full"]);
    assert_eq!(expected.matches("punctuation").count(), 1);
    assert!(expected.find("Working").unwrap() < expected.find("punctuation").unwrap());
    assert!(expected.find("punctuation").unwrap() < expected.find("Finished").unwrap());
    assert!(!expected.contains("hunter2"));
    let export = aj(root, &["export"]);
    assert!(export.contains(r#""ir_version":"1.0.0""#));
    assert_eq!(export.matches(r#""event":"user_message""#).count(), 1);
    assert!(!export.contains("hunter2"));
    let fresh = hashes(&db);
    // Recreate what the previous scanner stored, including stable IDs and an edited final report.
    let conn = Connection::open(&db).unwrap();
    conn.execute_batch(
        "DELETE FROM turn_items WHERE item_type='user_message';
        UPDATE turn_items SET seq=1 WHERE source_event_id='done';
        INSERT INTO logical_projects(id,name,created_at) VALUES(1,'Demo','t');
        UPDATE sessions SET project_id=1, assignment_source='manual';
        UPDATE session_daily_slices SET project_id_override=1,ignore_state='included';
        INSERT INTO human_nodes(period_kind,period_key,sort_key,body,created_at,updated_at)
        VALUES('daily','2026-05-01','a','Note','t','t');
        INSERT INTO reports(id,report_type,period_key,status,current_version_id)
        VALUES(1,'daily','2026-05-01','final',1);
        INSERT INTO report_versions(id,report_id,origin,markdown_content,language,created_at)
        VALUES(1,1,'user_edit','Edited [#S1.T0]','en','t');",
    )
    .unwrap();
    let old = hashes(&db);
    assert!(old
        .iter()
        .zip(&fresh)
        .all(|(a, b)| a.0 != b.0 && a.1 != b.1));
    conn.execute_batch(
        "DROP TRIGGER active_turn_supersedes_copy; DROP TRIGGER active_usage_supersedes_copy; DROP TABLE shared_history;
         DROP TABLE pending_history;
         ALTER TABLE logical_projects DROP COLUMN category_id;
         ALTER TABLE logical_projects DROP COLUMN icon;
         DROP TABLE project_categories;
         ALTER TABLE source_files DROP COLUMN followup_revision;
         PRAGMA user_version=14;",
    )
    .unwrap();
    drop(conn);
    aj(root, &["migrate"]);
    assert_eq!(fs::read_dir(root.join("data/backups")).unwrap().count(), 1);
    fs::rename(&file, root.join("paused")).unwrap();
    assert!(aj(root, &["scan"]).contains("unavailable 1"));
    fs::rename(root.join("paused"), &file).unwrap();
    let conn = Connection::open(&db).unwrap();
    conn.execute_batch(
        "CREATE TRIGGER interrupt BEFORE UPDATE ON source_files
        BEGIN SELECT RAISE(ABORT,'interrupted'); END;",
    )
    .unwrap();
    assert!(aj(root, &["scan"]).contains("1 failed"));
    assert_eq!(old, hashes(&db));
    conn.execute_batch("DROP TRIGGER interrupt;").unwrap();
    assert!(aj(root, &["scan", "--since=-1"]).contains("recovered 1"));
    assert_eq!(fresh, hashes(&db));
    assert_eq!(expected, aj(root, &["show", "sample", "--full"]));
    assert!(aj(root, &["search", "punctuation"]).contains("punctuation"));
    assert!(aj(root, &["digest", "S1"]).contains("punctuation"));
    assert!(aj(root, &["scan"]).contains("1 unchanged"));
    let preserved: i64 = conn
        .query_row(
            "SELECT count(*) FROM session_daily_slices s
        JOIN sessions se ON se.id=s.session_id JOIN turns t ON t.session_id=se.id
        JOIN turn_items i ON i.turn_id=t.id, reports r, report_versions v, human_nodes n
        WHERE s.id=1 AND s.project_id_override=1 AND s.ignore_state='included' AND se.project_id=1
        AND t.id=1 AND t.turn_index=0 AND i.id=3 AND i.source_event_id='done' AND i.seq=2
        AND r.status='final' AND r.current_version_id=v.id AND v.markdown_content='Edited [#S1.T0]'
        AND n.body='Note'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(preserved, 1);
    // A new input in the next read belongs to the existing last turn.
    let tail = history
        .lines()
        .nth(2)
        .unwrap()
        .replace("extra", "later")
        .replace("punctuation", "spelling");
    fs::write(&file, format!("{history}{tail}\n")).unwrap();
    aj(root, &["scan"]);
    let show = aj(root, &["show", "sample"]);
    assert!(show.find("Next request").unwrap() < show.find("spelling").unwrap());
    assert_eq!(show.matches("punctuation").count(), 1);
    // A rewrite with the same delivered input twice still inserts it just once, in order.
    let inserted = tail
        .replace("later", "new-delivery")
        .replace("spelling", "formatting");
    let rewritten = history.replacen("Begin", "Begin again", 1).replacen(
        history.lines().nth(2).unwrap(),
        &format!("{inserted}\n{inserted}"),
        1,
    );
    fs::write(&file, &rewritten).unwrap();
    aj(root, &["scan"]);
    let show = aj(root, &["show", "sample", "--full"]);
    assert_eq!(show.matches("formatting").count(), 1);
    assert!(show.find("formatting").unwrap() < show.find("Finished").unwrap());
    // A malformed historical line makes coverage partial. Healthy records still
    // merge, and a later tail triggers one retry without multiplying health counts.
    let damaged = format!("{{broken}}\n{rewritten}{tail}\n");
    fs::write(&file, &damaged).unwrap();
    aj(root, &["scan"]);
    conn.execute_batch("UPDATE source_files SET followup_revision=0;")
        .unwrap();
    let health = || {
        conn.query_row(
            "SELECT error_count, followup_revision FROM source_files",
            [],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
        )
        .unwrap()
    };
    assert!(aj(root, &["scan"]).contains("partial 1"));
    assert_eq!(health(), (1, -1));
    assert!(aj(root, &["scan"]).contains("1 unchanged"));
    let appended = tail
        .replace("later", "another")
        .replace("spelling", "grammar");
    fs::write(&file, format!("{damaged}{appended}\n")).unwrap();
    assert!(aj(root, &["scan"]).contains("partial 1"));
    assert_eq!(health(), (1, -1));
    assert_eq!(aj(root, &["show", "sample"]).matches("grammar").count(), 1);
    drop(conn);
    fs::remove_dir_all(root).unwrap();
}
