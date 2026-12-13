//! Golden test: parses the session samples under fixtures/ into IR events and compares them verbatim with the expected output.
//!
//! The samples are hand-written synthetic data covering every known record shape. When a Claude Code
//! upgrade changes the format, extend the samples first, then fix the adapter. To update the expected output:
//! `UPDATE_GOLDEN=1 cargo test -p aj-adapter-claude --test golden`

use std::path::PathBuf;

use aj_adapter::{SourceAdapter, SourceFile};
use aj_adapter_claude::ClaudeAdapter;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/claude")
}

#[test]
fn basic_session_matches_golden() {
    let path = fixtures().join("basic.jsonl");
    let size = std::fs::metadata(&path).unwrap().len();
    let file = SourceFile {
        path,
        source_session_id: "basic".into(),
        size,
        mtime: 0,
        revision: None,
    };
    let out = ClaudeAdapter::new(vec![fixtures()])
        .parse(&file, 0)
        .unwrap();

    // A line of bad JSON is counted without aborting; the trailing partial line is left for next time.
    assert_eq!(out.error_count, 1);
    assert!(out.new_offset < size);
    // api-request is skipped without deserializing; unrelated attachments and system records are skipped.
    // Two records inherited from the parent session are skipped as well.
    assert_eq!(out.skipped_lines, 5);

    let actual: String = out
        .events
        .iter()
        .map(|e| serde_json::to_string(e).unwrap() + "\n")
        .collect();
    let golden_path = fixtures().join("basic.events.jsonl");
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&golden_path, &actual).unwrap();
    }
    let expected = std::fs::read_to_string(&golden_path)
        .expect("missing expected output; generate it with UPDATE_GOLDEN=1");
    assert_eq!(actual, expected);
}

#[test]
fn parsing_from_offset_yields_only_new_events() {
    let path = fixtures().join("basic.jsonl");
    let size = std::fs::metadata(&path).unwrap().len();
    let file = SourceFile {
        path,
        source_session_id: "basic".into(),
        size,
        mtime: 0,
        revision: None,
    };
    let adapter = ClaudeAdapter::new(vec![fixtures()]);
    let full = adapter.parse(&file, 0).unwrap();
    let again = adapter.parse(&file, full.new_offset).unwrap();
    assert!(again.events.is_empty());
    assert_eq!(again.new_offset, full.new_offset);
}

#[test]
fn discovery_reads_every_root() {
    let base = std::env::temp_dir().join(format!("aj-claude-roots-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (a, b) = (base.join("a"), base.join("b"));
    for (root, id) in [(&a, "s1"), (&b, "s2")] {
        let project = root.join("-Users-u-p");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join(format!("{id}.jsonl")), b"{}\n").unwrap();
    }
    let missing = base.join("missing");
    let found = ClaudeAdapter::new(vec![a, missing, b]).discover().unwrap();
    let ids: Vec<&str> = found.iter().map(|f| f.source_session_id.as_str()).collect();
    assert_eq!(ids, ["s1", "s2"]);
    std::fs::remove_dir_all(&base).ok();
}
