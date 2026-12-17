//! Scan synthetic forks through the registered adapter, including previously stored duplicates.

use aj_adapter::FolderSettings;
use aj_core::{scan::ScanOptions, Config};
use aj_ir::AgentId;
use aj_report::scan::scan;
use aj_store::{IgnoreState, Store};
use chrono::Utc;
use std::fs;

const SOURCE: &str = include_str!("../../../fixtures/antigravity/fork.jsonl");
const OLD: &str = "11111111-1111-1111-1111-111111111111";
const NEW: &str = "22222222-2222-2222-2222-222222222222";

#[test]
fn repair_preserves_choices_retries_and_appends() {
    let root = std::env::temp_dir().join(format!(
        "lantai-forks-{}-{}",
        std::process::id(),
        Utc::now().timestamp_micros()
    ));
    let brain = root.join("brain");
    let write = |id: &str, content: &str| {
        let dir = brain.join(id).join(".system_generated/logs");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("transcript_full.jsonl"), content).unwrap();
    };
    write(OLD, SOURCE);
    std::thread::sleep(std::time::Duration::from_millis(25));
    let fork = SOURCE
        .replace(OLD, NEW)
        .replace("Revise the plan", "Another direction")
        .replace("\"step_index\":3", "\"step_index\":4")
        .replace("\"step_index\":2", "\"step_index\":3");
    write(NEW, &fork);
    let adapters = aj_sources::build_adapters(
        &root.join("data"),
        &|_| FolderSettings {
            roots: vec![brain.clone()],
            include_default: false,
        },
        |id| *id == AgentId::ANTIGRAVITY,
    );
    let adapter = adapters[0].as_ref();
    let mut store = Store::open_in_memory().unwrap();
    let run = |store: &mut Store| {
        let report = scan(
            store,
            &[adapter],
            &Config::default(),
            &Utc,
            &ScanOptions::default(),
        )
        .unwrap();
        assert_eq!(report.files_failed, 0);
        report
    };
    // Make each source available separately to simulate two legacy cursors.
    for id in [OLD, NEW] {
        let hidden = root.join(id);
        fs::rename(brain.join(id), &hidden).unwrap();
        assert_eq!(run(&mut store).new_turns, 2);
        fs::rename(hidden, brain.join(id)).unwrap();
    }
    let id = store.find_sessions_by_prefix(NEW).unwrap()[0].id;
    let project = store.create_project("Demo", None).unwrap();
    store.assign_manual(id, Some(project)).unwrap();
    store.set_session_note(id, Some("Keep")).unwrap();
    let before = store.slices_for_session(id).unwrap();
    assert_eq!(before.len(), 2);
    store
        .set_slice_ignore_state(before[0].id, IgnoreState::Ignored)
        .unwrap();
    assert_eq!(run(&mut store).files_unchanged, 2);
    assert_eq!(store.all_turns(id).unwrap().len(), 2);
    store
        .set_slice_ignore_state(before[0].id, IgnoreState::Inherit)
        .unwrap();
    store
        .set_slice_ignore_state(before[1].id, IgnoreState::Included)
        .unwrap();
    assert_eq!(run(&mut store).files_unchanged, 2);
    let after = store.slices_for_session(id).unwrap();
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].id, before[1].id);
    assert_eq!(after[0].ignore_state, IgnoreState::Included);
    let session = store.session(id).unwrap().unwrap();
    assert_eq!(session.project_id, Some(project));
    assert_eq!(session.user_note.as_deref(), Some("Keep"));
    assert_eq!(session.title.as_deref(), Some("Another direction"));
    assert_eq!(store.all_turns(id).unwrap()[0].turn_index, 1);
    assert_eq!(run(&mut store).new_turns, 0);
    let extra = SOURCE
        .lines()
        .next()
        .unwrap()
        .replace("\"step_index\":0", "\"step_index\":5")
        .replace("03T23", "04T02");
    write(NEW, &format!("{fork}{extra}\n"));
    assert_eq!(run(&mut store).new_turns, 1);
    assert_eq!(store.all_turns(id).unwrap().len(), 2);
    fs::remove_dir_all(brain.join(OLD)).unwrap();
    write(NEW, &format!("{fork}{extra}\n").replacen('{', "{ ", 1));
    assert_eq!(run(&mut store).new_turns, 0);
    let sources = store.shared_sources(id).unwrap();
    assert_eq!(sources.len(), 1);
    let original = store.find_sessions_by_prefix(OLD).unwrap()[0].id;
    assert_eq!(sources[0].session_id, original);
    assert_eq!(
        sources[0].slice_id,
        store.slices_for_session(original).unwrap()[0].id
    );
    assert_eq!(sources[0].turns, [0]);
    assert_eq!(store.all_turns(id).unwrap().len(), 2);
    assert_eq!(
        store.session(id).unwrap().unwrap().project_id,
        Some(project)
    );
    fs::remove_dir_all(root).unwrap();
}
