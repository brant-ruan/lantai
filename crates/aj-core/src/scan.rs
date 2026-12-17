//! Incremental scan: discover source files, parse from the cursor, ingest, reslice, assign projects.

mod forks;
mod shared;
pub use forks::{reconcile_forks, RedirectReports, Redirects};
pub use shared::backfill_shared_history;

use aj_adapter::{ParseOutput, SourceAdapter, SourceFile};
use aj_ir::{AgentId, IrEvent};
use aj_store::{CursorRow, IngestStats, Recovery, SessionRow, Store};
use anyhow::Result;
use chrono::{TimeZone, Utc};

use crate::project::{evaluate_all, EvaluateStats};
use crate::redact::redact_event;
use crate::{slice, Config, INTERNAL_TASK_FINGERPRINT};

#[derive(Debug, Default, Clone)]
pub struct ScanOptions {
    /// Skip files seen for the first time whose modification time is older than this many days (the backfill range).
    pub since_days: Option<i64>,
}

#[derive(Debug, Default, Clone)]
pub struct ScanReport {
    pub files_seen: u64,
    pub files_parsed: u64,
    pub files_unchanged: u64,
    pub files_too_old: u64,
    pub files_failed: u64,
    pub files_reset: u64,
    pub bytes_read: u64,
    pub new_turns: u64,
    pub new_items: u64,
    pub recovered: u64,
    pub replayed: u64,
    pub changed: u64,
    pub unavailable: u64,
    pub partial: u64,
    pub parse_errors: u64,
    pub unknown_records: u64,
    pub failures: Vec<String>,
    /// Result of re-evaluating assignments by rule after the scan.
    pub assignment: EvaluateStats,
}

pub fn scan<Tz: TimeZone>(
    store: &mut Store,
    adapters: &[&dyn SourceAdapter],
    cfg: &Config,
    tz: &Tz,
    opts: &ScanOptions,
    redirect: RedirectReports,
) -> Result<ScanReport> {
    let mut report = ScanReport::default();
    let cutoff = opts.since_days.map(|d| Utc::now().timestamp() - d * 86_400);

    for adapter in adapters {
        // One agent whose sources cannot be listed (e.g. its database is mid-write) does not stop the others.
        let files = match adapter.discover() {
            Ok(files) => one_file_per_session(files),
            Err(e) => {
                report
                    .failures
                    .push(format!("{}: {e:#}", adapter.agent().product_name()));
                continue;
            }
        };
        // History checks, like files, fail for one agent without stopping the scan.
        let product = adapter.agent().product_name().to_owned();
        if let Err(e) = backfill_shared_history(store, *adapter, &files) {
            report.failures.push(format!("{product}: {e:#}"));
        }
        let revision = i64::from(adapter.followup_revision());
        if revision > 0 {
            let available: std::collections::HashSet<_> =
                files.iter().map(|f| &f.source_session_id).collect();
            report.unavailable += store
                .pending_followups(&adapter.agent(), revision)?
                .iter()
                .filter(|id| !available.contains(id))
                .count() as u64;
        }
        for file in &files {
            report.files_seen += 1;
            // One failing file does not affect the others.
            let mut attempt = || scan_file(store, *adapter, file, cfg, tz, cutoff, &mut report);
            let result = attempt().or_else(|e| {
                if e.is::<CursorChanged>() {
                    attempt()
                } else {
                    Err(e)
                }
            });
            if let Err(e) = result {
                report.files_failed += 1;
                report
                    .failures
                    .push(format!("{}: {e:#}", file.path.display()));
            }
        }
        if let Err(e) = reconcile_forks(store, *adapter, &files, cfg, tz, redirect) {
            report.failures.push(format!("{product}: {e:#}"));
        }
    }
    // Rules are evaluated once at the end: new sessions need it, and directories or rules of old sessions may have changed too.
    report.assignment = evaluate_all(store, &|session| normalized_cwd(adapters, session))?;
    Ok(report)
}

#[derive(Debug)]
struct CursorChanged;

impl std::fmt::Display for CursorChanged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("source cursor changed during scan")
    }
}

impl std::error::Error for CursorChanged {}

#[allow(clippy::too_many_arguments)]
fn scan_file<Tz: TimeZone>(
    store: &mut Store,
    adapter: &dyn SourceAdapter,
    file: &SourceFile,
    cfg: &Config,
    tz: &Tz,
    cutoff: Option<i64>,
    report: &mut ScanReport,
) -> Result<()> {
    let agent = adapter.agent();
    let path_str = file.path.to_string_lossy().into_owned();
    let cursor = store.cursor(&agent, &file.source_session_id)?;

    let revision = i64::from(adapter.followup_revision());
    let replay = cursor
        .as_ref()
        .is_some_and(|c| needs_replay(c, file, &path_str, revision));
    let Some(from_offset) = scan_offset(file, &path_str, cursor.as_ref(), replay, cutoff, report)?
    else {
        return Ok(());
    };
    let from_offset = if from_offset > 0
        && adapter.history_check().is_some()
        && store.only_shared_turns(&agent, &file.source_session_id)?
    {
        0
    } else {
        from_offset
    };
    let reset = cursor.is_some() && from_offset == 0;
    let mut history = if replay && from_offset > 0 {
        Some(read_history(adapter, file, from_offset)?)
    } else {
        None
    };
    let mut parsed = adapter.parse(file, from_offset)?;
    parsed.events.iter_mut().for_each(redact_event);
    let current = CursorRow {
        current_path: path_str,
        size: file.size,
        mtime: file.mtime,
        byte_offset: parsed.new_offset,
        head_hash: match &file.revision {
            Some(rev) => rev.clone(),
            None => aj_adapter::prefix_hash(&file.path, file.size)?,
        },
        followup_revision: revision,
    };
    let errors = parsed.error_count + history.as_ref().map_or(0, |prefix| prefix.error_count);
    let (stats, recovery, partial) = store.atomic(|store| {
        anyhow::ensure!(
            store.cursor(&agent, &file.source_session_id)? == cursor,
            CursorChanged
        );
        if adapter.history_check().is_some() {
            let saved = store.shared_events(&agent, &file.source_session_id)?;
            shared::filter(&mut parsed.events, &saved);
            if let Some(prefix) = &mut history {
                shared::filter(&mut prefix.events, &saved);
            }
        }
        let (stats, recovery) = merge_events(
            store,
            &agent,
            &file.source_session_id,
            history.as_ref(),
            &parsed,
            reset && revision > 0,
        )?;
        if stats.new_turns > 0 || stats.new_items > 0 {
            slice::reslice_session(store, stats.session_id, cfg, tz)?;
        } else if let Some(session) = recovery.changed_session {
            slice::reslice_session(store, session, cfg, tz)?;
        }
        let internal = parsed.events.iter().any(|event| {
            matches!(event, IrEvent::TurnStart { user_prompt, .. }
                if user_prompt.contains(INTERNAL_TASK_FINGERPRINT))
        });
        if internal {
            store.set_session_ignored(stats.session_id, true)?;
        }
        let partial = recovery.partial || stats.orphans > 0 || (replay && errors > 0);
        let mut current = current;
        if partial {
            current.followup_revision = -revision;
        }
        let last_error = parsed
            .last_error
            .as_deref()
            .or_else(|| history.as_ref()?.last_error.as_deref());
        store.save_cursor(
            &agent,
            &file.source_session_id,
            &current,
            reset || history.is_some(),
            errors,
            stats.unknown,
            last_error,
        )?;
        Ok((stats, recovery, partial))
    })?;
    report.files_reset +=
        u64::from(reset && file.revision.is_none() && cursor.is_some_and(|c| c.byte_offset > 0));
    report.files_parsed += 1;
    report.bytes_read += parsed
        .new_offset
        .saturating_sub(if replay { 0 } else { from_offset });
    report.parse_errors += errors;
    report.new_turns += stats.new_turns;
    report.new_items += stats.new_items + recovery.inserted;
    report.unknown_records += stats.unknown;
    report.recovered += recovery.inserted;
    report.changed += u64::from(recovery.inserted > 0);
    report.replayed += u64::from(replay || (reset && revision > 0));
    report.partial += u64::from(partial);
    Ok(())
}

/// Negative revisions indicate partial coverage. Retry once the source or adapter changes.
fn needs_replay(c: &CursorRow, file: &SourceFile, path: &str, revision: i64) -> bool {
    c.followup_revision < revision
        && (c.followup_revision != -revision
            || c.size != file.size
            || c.mtime != file.mtime
            || c.current_path != path)
}

/// Decide whether to open the source and which byte starts its unconsumed tail.
fn scan_offset(
    file: &SourceFile,
    path: &str,
    cursor: Option<&CursorRow>,
    replay: bool,
    cutoff: Option<i64>,
    report: &mut ScanReport,
) -> Result<Option<u64>> {
    let Some(c) = cursor else {
        if cutoff.is_some_and(|limit| file.mtime < limit) {
            report.files_too_old += 1;
            return Ok(None);
        }
        return Ok(Some(0));
    };
    let unchanged = match &file.revision {
        Some(version) => *version == c.head_hash,
        None => c.size == file.size && c.mtime == file.mtime,
    };
    if !replay && unchanged && c.current_path == path {
        report.files_unchanged += 1;
        return Ok(None);
    }
    if file.revision.is_some()
        || file.size < c.byte_offset
        || aj_adapter::prefix_hash(&file.path, c.size)? != c.head_hash
    {
        return Ok(Some(0));
    }
    Ok(Some(c.byte_offset))
}

fn read_history(adapter: &dyn SourceAdapter, file: &SourceFile, end: u64) -> Result<ParseOutput> {
    let mut prefix = adapter.parse_prefix(file, end)?;
    anyhow::ensure!(prefix.new_offset == end, "incomplete historical prefix");
    prefix.events.iter_mut().for_each(redact_event);
    Ok(prefix)
}

/// Reconcile the old prefix separately from normal tail ingestion. A rewritten
/// file has no trustworthy split point, so reconcile after storing its ordinary items.
fn merge_events(
    store: &Store,
    agent: &AgentId,
    source: &str,
    history: Option<&ParseOutput>,
    parsed: &ParseOutput,
    rewritten: bool,
) -> Result<(IngestStats, Recovery)> {
    let empty = parsed
        .events
        .iter()
        .all(|e| matches!(e, IrEvent::Unknown { .. }));
    if rewritten && !empty {
        return store.ingest_rewritten(agent, source, &parsed.events);
    }
    let mut recovery = Recovery::default();
    let mut prefix_unknown = 0;
    if let Some(prefix) = history {
        recovery = store.recover_followups(agent, source, &prefix.events)?;
        prefix_unknown = prefix
            .events
            .iter()
            .filter(|e| matches!(e, IrEvent::Unknown { .. }))
            .count() as u64;
    }
    let mut stats = if empty {
        IngestStats {
            unknown: parsed.events.len() as u64,
            ..Default::default()
        }
    } else {
        store.ingest(agent, source, &parsed.events)?
    };
    stats.unknown += prefix_unknown;
    Ok((stats, recovery))
}

/// Keep one file per session ID: the most recently modified, then the larger, then the first
/// listed. A session reachable through two folders (a synced copy, overlapping roots) would
/// otherwise move its cursor between paths and be reparsed on every scan. Order is kept.
pub fn one_file_per_session(files: Vec<SourceFile>) -> Vec<SourceFile> {
    let mut out: Vec<SourceFile> = Vec::with_capacity(files.len());
    let mut index: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for file in files {
        match index.get(&file.source_session_id) {
            Some(&i) => {
                if (file.mtime, file.size) > (out[i].mtime, out[i].size) {
                    out[i] = file;
                }
            }
            None => {
                index.insert(file.source_session_id.clone(), out.len());
                out.push(file);
            }
        }
    }
    out
}

/// Using the matching adapter, normalize a session's working directory.
pub fn normalized_cwd(adapters: &[&dyn SourceAdapter], session: &SessionRow) -> Option<String> {
    let cwd = session.detected_cwd.as_deref()?;
    let adapter = adapters.iter().find(|a| a.agent() == session.agent)?;
    Some(adapter.normalize_cwd(cwd))
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;

    /// A database-backed source: one session whose content version the test controls.
    struct Versioned {
        revision: RefCell<String>,
        parses: Cell<u32>,
        fail_discover: Cell<bool>,
        /// Parse into unknown records only, as a file that is not this agent's would.
        unknown_only: Cell<bool>,
    }

    impl Versioned {
        fn new() -> Self {
            Self {
                revision: RefCell::new("r1".into()),
                parses: Cell::new(0),
                fail_discover: Cell::new(false),
                unknown_only: Cell::new(false),
            }
        }
    }

    impl SourceAdapter for Versioned {
        fn agent(&self) -> AgentId {
            AgentId::OPENCODE
        }

        fn discover(&self) -> Result<Vec<SourceFile>> {
            if self.fail_discover.get() {
                anyhow::bail!("database changed while copying");
            }
            Ok(vec![SourceFile {
                // Does not exist: a revision-based source must never need the file head.
                path: "/nonexistent/opencode.db".into(),
                source_session_id: "ses_1".into(),
                size: 0,
                mtime: Utc::now().timestamp(),
                revision: Some(self.revision.borrow().clone()),
            }])
        }

        fn parse(&self, _file: &SourceFile, from_offset: u64) -> Result<ParseOutput> {
            assert_eq!(
                from_offset, 0,
                "revision sources always reparse whole sessions"
            );
            self.parses.set(self.parses.get() + 1);
            if self.unknown_only.get() {
                let unknown = |t: &str| IrEvent::Unknown { raw_type: t.into() };
                return Ok(ParseOutput {
                    events: vec![unknown("hello"), unknown("world")],
                    ..Default::default()
                });
            }
            Ok(ParseOutput {
                events: vec![IrEvent::TurnStart {
                    source_event_id: "msg_1".into(),
                    timestamp: Utc::now(),
                    user_prompt: "hello".into(),
                }],
                ..Default::default()
            })
        }
    }

    fn file(path: &str, id: &str, mtime: i64, size: u64) -> SourceFile {
        SourceFile {
            path: path.into(),
            source_session_id: id.into(),
            size,
            mtime,
            revision: None,
        }
    }

    #[test]
    fn one_file_is_kept_per_session() {
        let kept = one_file_per_session(vec![
            file("/a/s1.jsonl", "s1", 100, 10),
            file("/a/s2.jsonl", "s2", 100, 10),
            file("/b/s1.jsonl", "s1", 200, 5),
            file("/b/s2.jsonl", "s2", 100, 20),
            file("/c/s2.jsonl", "s2", 100, 20),
            file("/c/s3.jsonl", "s3", 1, 1),
        ]);
        let paths: Vec<_> = kept.iter().map(|f| f.path.to_str().unwrap()).collect();
        // Newest wins; on equal times the larger; on a full tie the first listed. Order is kept.
        assert_eq!(paths, ["/b/s1.jsonl", "/b/s2.jsonl", "/c/s3.jsonl"]);
        assert!(one_file_per_session(Vec::new()).is_empty());
    }

    #[test]
    fn revision_decides_whether_a_session_is_reparsed() {
        let mut store = Store::open_in_memory().unwrap();
        let adapter = Versioned::new();
        let run = |store: &mut Store| {
            scan(
                store,
                &[&adapter],
                &Config::default(),
                &Utc,
                &ScanOptions::default(),
                |_, _| unreachable!(),
            )
            .unwrap()
        };

        let first = run(&mut store);
        assert_eq!((first.files_parsed, first.new_turns), (1, 1));
        let again = run(&mut store);
        assert_eq!((again.files_parsed, again.files_unchanged), (0, 1));

        *adapter.revision.borrow_mut() = "r2".into();
        let changed = run(&mut store);
        // Reparsed, deduplicated, and not counted as a rewrite.
        assert_eq!(
            (changed.files_parsed, changed.new_turns, changed.files_reset),
            (1, 0, 0)
        );
        assert_eq!(adapter.parses.get(), 2);

        // An agent whose sources cannot be listed is reported, not fatal.
        adapter.fail_discover.set(true);
        let failed = run(&mut store);
        assert_eq!(failed.failures.len(), 1);
    }

    #[test]
    fn a_file_of_unknown_records_stores_no_session() {
        let mut store = Store::open_in_memory().unwrap();
        let adapter = Versioned::new();
        adapter.unknown_only.set(true);
        let run = |store: &mut Store| {
            scan(
                store,
                &[&adapter],
                &Config::default(),
                &Utc,
                &ScanOptions::default(),
                |_, _| unreachable!(),
            )
            .unwrap()
        };

        let first = run(&mut store);
        assert_eq!(
            (first.files_parsed, first.unknown_records, first.new_turns),
            (1, 2, 0)
        );
        assert_eq!(store.session_count().unwrap().0, 0, "no empty session");
        // The cursor is kept, so an unchanged file is not read again.
        assert!(store.cursor(&AgentId::OPENCODE, "ses_1").unwrap().is_some());
        assert_eq!(run(&mut store).files_unchanged, 1);

        // Once the file holds records of this agent, the session is stored.
        adapter.unknown_only.set(false);
        *adapter.revision.borrow_mut() = "r2".into();
        assert_eq!(run(&mut store).new_turns, 1);
        assert_eq!(store.session_count().unwrap().0, 1);
    }
}
