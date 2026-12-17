//! Record redacted copies and exclude exact replays before they affect active turns.

use crate::redact::redact_event;
use aj_adapter::{CopiedHistory, HistoryCheck, SourceAdapter, SourceFile};
use aj_ir::IrEvent;
use aj_store::{SharedEvents, Store};
use anyhow::Result;
use std::collections::HashMap;

fn opening(event: &IrEvent) -> Option<&str> {
    match event {
        IrEvent::TurnStart {
            source_event_id, ..
        } => Some(source_event_id),
        _ => None,
    }
}

fn activity(event: &IrEvent) -> bool {
    !matches!(
        event,
        IrEvent::SessionTitle { .. } | IrEvent::SessionMeta { .. } | IrEvent::Unknown { .. }
    )
}

pub(super) fn capture(
    adapter: &dyn SourceAdapter,
    file: &SourceFile,
    copy: &CopiedHistory,
) -> Result<SharedEvents> {
    let mut parsed = adapter.parse(file, 0)?;
    let mut shared = SharedEvents::default();
    if parsed.error_count != 0 || parsed.new_offset != file.size {
        return Ok(shared);
    }
    parsed.events.retain(activity);
    parsed.events.iter_mut().for_each(redact_event);
    if let Some(id) = &copy.repeated_usage {
        if let Some(snapshot) = parsed
            .events
            .into_iter()
            .find(|e| matches!(e,IrEvent::TokenUsage{source_event_id,..} if source_event_id==id))
        {
            shared.usage.insert(id.clone(), snapshot);
        }
    } else {
        for group in parsed.events.chunk_by(|_, b| opening(b).is_none()) {
            if let Some(id) = opening(&group[0]) {
                if copy.openings.iter().any(|o| o == id) {
                    shared.turns.insert(id.to_owned(), group.to_vec());
                }
            }
        }
    }
    Ok(shared)
}

/// Compare complete groups, not just IDs. An extra reply in the last turn is real work.
pub(super) fn filter(events: &mut Vec<IrEvent>, saved: &SharedEvents) {
    if saved.turns.is_empty() && saved.usage.is_empty() {
        return;
    }
    let mut drop = vec![false; events.len()];
    let mut offset = 0;
    for group in events.chunk_by(|_, b| opening(b).is_none()) {
        let shared = opening(&group[0])
            .and_then(|id| saved.turns.get(id))
            .is_some_and(|original| group.iter().filter(|e| activity(e)).eq(original));
        for event in group {
            drop[offset] = shared && activity(event)
                || matches!(event,IrEvent::TokenUsage{source_event_id,..} if saved.usage.get(source_event_id)==Some(event));
            offset += 1;
        }
    }
    let mut flags = drop.into_iter();
    events.retain(|_| !flags.next().unwrap());
}

/// Fill pre-migration relationships without ingesting the copied events again.
pub fn backfill_shared_history(
    store: &Store,
    adapter: &dyn SourceAdapter,
    files: &[SourceFile],
) -> Result<usize> {
    let agent = adapter.agent();
    let check = match adapter.history_check() {
        Some(HistoryCheck::MatchingOpening(f) | HistoryCheck::DeclaredParent(f)) => f,
        None => return Ok(0),
    };
    let pending = store.pending_history(&agent)?;
    if pending.is_empty() {
        return Ok(0);
    }
    let available: HashMap<_, _> = files.iter().map(|f| (&f.source_session_id, f)).collect();
    let mut restored = 0;
    let mut failed = None;
    for (parent, child) in pending {
        let (Some(left), Some(right)) = (available.get(&parent), available.get(&child)) else {
            continue;
        };
        // One pair that cannot be checked must not keep the remaining pairs pending.
        let one = || -> Result<usize> {
            let evidence = match check(left, right).filter(|c| c.child == child) {
                Some(copy) => Some((capture(adapter, right, &copy)?, copy.rewritten_times)),
                None => None,
            };
            store.atomic(|s| {
                let count = match &evidence {
                    Some((groups, rebased)) => {
                        s.restore_shared_events(&agent, &child, groups, *rebased)?
                    }
                    None => 0,
                };
                s.finish_history_check(&agent, &child)?;
                Ok(count)
            })
        };
        match one() {
            Ok(count) => restored += count,
            Err(e) => {
                failed.get_or_insert_with(|| e.context(format!("shared history of {child}")));
            }
        }
    }
    if let Some(e) = failed {
        return Err(e);
    }
    Ok(restored)
}
