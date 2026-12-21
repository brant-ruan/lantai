//! Validate the exact turn data behind content hashes used for day and week previews.
//! The cache never holds session text, generated output, or a decision about a report.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Mutex;

use aj_core::dehydrate::dehydrate_with;
use aj_store::{SessionRow, SliceRow, Store, TurnItem, TurnRow};
use anyhow::Result;
use chrono::TimeZone;
use sha2::{Digest, Sha256};

use super::Planner;
use crate::manifest::{project_key, CurrentInputs, ProjectEntry};
use crate::material::UNASSIGNED;
use crate::summarize::turn_content_hash;

#[derive(Clone)]
struct Entry {
    stamp: [u8; 32],
    content: Option<String>,
}

#[derive(Default)]
pub struct InputCache(Mutex<HashMap<i64, Entry>>);

// Hash is only used within this process. Derived Hash implementations include
// new turn fields automatically. Compare the full digest, never a truncated key.
#[derive(Default)]
struct Stamp(Sha256);

impl Hasher for Stamp {
    fn write(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }

    fn finish(&self) -> u64 {
        let digest = self.0.clone().finalize();
        u64::from_le_bytes(digest[..8].try_into().unwrap())
    }
}

impl Stamp {
    fn new(session: &SessionRow) -> Self {
        let mut stamp = Self::default();
        (&session.detected_cwd, &session.user_note).hash(&mut stamp);
        stamp
    }

    fn add(&mut self, turn: &TurnRow, items: &[TurnItem], tz: &impl TimeZone) {
        turn.hash(self);
        items.hash(self);
        // Both opening and follow-up times are printed in local time.
        turn.started_at.with_timezone(tz).naive_local().hash(self);
        for item in items {
            if let TurnItem::UserMessage { timestamp, .. } = item {
                timestamp.with_timezone(tz).naive_local().hash(self);
            }
        }
    }
}

impl Planner<'_> {
    pub(super) fn inputs<Tz: TimeZone>(
        &self,
        store: &Store,
        tz: &Tz,
        dates: &[String],
    ) -> Result<CurrentInputs>
    where
        Tz::Offset: std::fmt::Display,
    {
        let mut current = CurrentInputs::new();
        for date in dates {
            for slice in store.slices_for_date(date)? {
                anyhow::ensure!(!(self.cancelled)(), "batch plan superseded");
                let Some(session) = store.session(slice.session_id)? else {
                    continue;
                };
                if slice.is_ignored(&session) {
                    continue;
                }
                let Some(hash) = self.content(store, tz, &session, &slice)? else {
                    continue;
                };
                let id = slice.effective_project(&session);
                let key = project_key(id);
                let entry = match current.entry(key) {
                    std::collections::btree_map::Entry::Occupied(o) => o.into_mut(),
                    std::collections::btree_map::Entry::Vacant(v) => {
                        let project = id.map(|id| store.project(id)).transpose()?.flatten();
                        v.insert(ProjectEntry {
                            name: project.map_or_else(|| UNASSIGNED.into(), |p| p.name),
                            ..Default::default()
                        })
                    }
                };
                entry.slices.insert(slice.id, hash);
            }
        }
        Ok(current)
    }

    fn content<Tz: TimeZone>(
        &self,
        store: &Store,
        tz: &Tz,
        session: &SessionRow,
        slice: &SliceRow,
    ) -> Result<Option<String>>
    where
        Tz::Offset: std::fmt::Display,
    {
        let cached = self
            .cache
            .and_then(|cache| cache.0.lock().ok()?.get(&slice.id).cloned());
        if let Some(entry) = cached {
            let mut stamp = Stamp::new(session);
            for turn in store.turns(session.id, slice.start_turn_index, slice.end_turn_index)? {
                stamp.add(&turn, &store.turn_items(turn.id)?, tz);
            }
            if stamp.0.finalize().as_slice() == entry.stamp {
                return Ok(entry.content);
            }
        }
        let mut stamp = self.cache.map(|_| Stamp::new(session));
        let d = dehydrate_with(store, session, slice, tz, |turn, items| {
            if let Some(stamp) = &mut stamp {
                stamp.add(&turn, &items, tz);
            }
        })?;
        let content = d
            .turns
            .iter()
            .any(|t| !t.text.trim().is_empty())
            .then(|| turn_content_hash(&d.turns, session.user_note.as_deref()));
        if let (Some(cache), Some(stamp)) = (self.cache, stamp) {
            if let Ok(mut entries) = cache.0.lock() {
                // A full scan larger than the limit must not evict the previous
                // scan's entire working set each time it wraps.
                const LIMIT: usize = 32_768;
                if entries.len() >= LIMIT && !entries.contains_key(&slice.id) {
                    return Ok(content);
                }
                entries.insert(
                    slice.id,
                    Entry {
                        stamp: stamp.0.finalize().into(),
                        content: content.clone(),
                    },
                );
            }
        }
        Ok(content)
    }
}
