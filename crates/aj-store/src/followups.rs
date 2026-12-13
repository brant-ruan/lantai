//! Reconcile historical human inputs without replacing turns, tools or their stable IDs.

use std::collections::{HashMap, HashSet};

use aj_ir::{AgentId, IrEvent};
use anyhow::Result;
use rusqlite::{params, OptionalExtension};

use crate::{ingest::insert_message, ItemType, Store};

#[derive(Default)]
pub struct Recovery {
    pub changed_session: Option<i64>,
    pub inserted: u64,
    pub partial: bool,
}

/// A replay can add messages only if the old items still occur in exactly their
/// stored order. Clock times can go backwards when the queue delivers a prompt.
fn aligned(existing: &[String], items: &[(&str, &IrEvent)]) -> bool {
    let known: HashSet<_> = existing.iter().map(String::as_str).collect();
    items
        .iter()
        .filter_map(|(id, event)| {
            (known.contains(id) || !matches!(event, IrEvent::UserMessage { .. })).then_some(*id)
        })
        .eq(existing.iter().map(String::as_str))
}

type Groups<'a> = HashMap<&'a str, Vec<(&'a str, &'a IrEvent)>>;

fn groups(events: &[IrEvent]) -> (bool, Groups<'_>) {
    let mut turns = HashMap::<_, Vec<_>>::new();
    let mut current = None;
    let mut seen = HashSet::new();
    let mut orphan = false;
    for event in events {
        let id = match event {
            IrEvent::TurnStart {
                source_event_id, ..
            } => {
                current = Some(source_event_id.as_str());
                continue;
            }
            IrEvent::UserMessage {
                source_event_id, ..
            }
            | IrEvent::AgentMessage {
                source_event_id, ..
            }
            | IrEvent::ToolAction {
                source_event_id, ..
            } => source_event_id.as_str(),
            _ => continue,
        };
        if let Some(turn) = current {
            if seen.insert(id) {
                turns.entry(turn).or_default().push((id, event));
            }
        } else if matches!(event, IrEvent::UserMessage { .. }) {
            orphan = true;
        }
    }
    turns.retain(|_, items| {
        items
            .iter()
            .any(|(_, e)| matches!(e, IrEvent::UserMessage { .. }))
    });
    (orphan, turns)
}

impl Store {
    pub fn recover_followups(
        &self,
        agent: &AgentId,
        source: &str,
        events: &[IrEvent],
    ) -> Result<Recovery> {
        let (partial, turns) = groups(events);
        let mut result = Recovery {
            partial,
            ..Recovery::default()
        };
        if turns.is_empty() {
            return Ok(result);
        }
        self.atomic(|s| s.apply_followups(agent, source, turns, &mut result))?;
        Ok(result)
    }

    fn apply_followups(
        &self,
        agent: &AgentId,
        source: &str,
        turns: Groups<'_>,
        result: &mut Recovery,
    ) -> Result<()> {
        for (opening, items) in turns {
            let ids: Option<(i64, i64)> = self
                .conn
                .query_row(
                    "SELECT t.session_id,t.id FROM turns t JOIN sessions s ON s.id=t.session_id
                     WHERE s.agent=?1 AND s.source_session_id=?2 AND t.source_event_id=?3",
                    params![agent.as_str(), source, opening],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let Some((session, turn)) = ids else {
                result.partial = true;
                continue;
            };
            let existing = self
                .conn
                .prepare("SELECT source_event_id FROM turn_items WHERE turn_id=?1 ORDER BY seq")?
                .query_map([turn], |r| r.get(0))?
                .collect::<rusqlite::Result<Vec<String>>>()?;
            if !aligned(&existing, &items) || self.owned_elsewhere(session, turn, &items)? {
                result.partial = true;
                continue;
            }
            let before = result.inserted;
            for (id, event) in &items {
                if let IrEvent::UserMessage {
                    timestamp, text, ..
                } = event
                {
                    if insert_message(
                        &self.conn,
                        session,
                        turn,
                        id,
                        *timestamp,
                        ItemType::UserMessage,
                        text,
                    )? {
                        result.inserted += 1;
                        result.changed_session = Some(session);
                    }
                }
            }
            if result.inserted != before {
                let mut update = self.conn.prepare(
                    "UPDATE turn_items SET seq=?1 WHERE session_id=?2
                     AND source_event_id=?3 AND turn_id=?4 AND seq<>?1",
                )?;
                for (seq, (id, _)) in items.iter().enumerate() {
                    update.execute(params![seq as i64, session, id, turn])?;
                }
            }
        }
        Ok(())
    }

    /// Whether a follow-up of this turn is already stored under another turn of the session.
    /// Such a conflict leaves the turn as it is and marks the source partial.
    fn owned_elsewhere(&self, session: i64, turn: i64, items: &[(&str, &IrEvent)]) -> Result<bool> {
        let mut owner = self
            .conn
            .prepare("SELECT turn_id FROM turn_items WHERE session_id=?1 AND source_event_id=?2")?;
        for (id, event) in items {
            if !matches!(event, IrEvent::UserMessage { .. }) {
                continue;
            }
            let stored: Option<i64> = owner
                .query_row(params![session, id], |r| r.get(0))
                .optional()?;
            if stored.is_some_and(|t| t != turn) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_events::{sample_events, t};

    #[test]
    fn a_follow_up_stored_under_another_turn_is_partial_not_an_error() {
        let store = Store::open_in_memory().unwrap();
        let agent = AgentId::CLAUDE;
        let prompt = |id: &str| IrEvent::TurnStart {
            source_event_id: id.into(),
            timestamp: t("2026-11-16T01:00:00Z"),
            user_prompt: id.into(),
        };
        let reply = |id: &str| IrEvent::AgentMessage {
            source_event_id: id.into(),
            timestamp: t("2026-11-16T01:00:10Z"),
            text: id.into(),
        };
        let input = IrEvent::UserMessage {
            source_event_id: "followup:f".into(),
            timestamp: t("2026-11-16T01:00:20Z"),
            text: "f".into(),
        };
        let stored = [
            prompt("u1"),
            reply("a1"),
            prompt("u2"),
            input.clone(),
            reply("a2"),
        ];
        let session = store.ingest(&agent, "demo", &stored).unwrap().session_id;
        // A replay that places the same follow-up in the first turn.
        let replay = [prompt("u1"), reply("a1"), input, prompt("u2"), reply("a2")];
        let result = store.recover_followups(&agent, "demo", &replay).unwrap();
        assert!(result.partial);
        assert_eq!(result.inserted, 0);
        let turns = store.all_turns(session).unwrap();
        assert_eq!(store.turn_items(turns[0].id).unwrap().len(), 1);
        assert_eq!(store.turn_items(turns[1].id).unwrap().len(), 2);
    }

    #[test]
    fn orphan_and_conflicting_order_never_append_to_the_last_turn() {
        let store = Store::open_in_memory().unwrap();
        let mut events = sample_events();
        let agent = AgentId::CLAUDE;
        let session = store.ingest(&agent, "demo", &events).unwrap().session_id;
        let input = IrEvent::UserMessage {
            source_event_id: "followup:example".into(),
            timestamp: t("2026-11-16T01:00:01Z"),
            text: "Check a second case".into(),
        };
        let orphan = store
            .recover_followups(&agent, "demo", std::slice::from_ref(&input))
            .unwrap();
        assert!(orphan.partial);
        events.insert(3, input);
        events.swap(2, 5);
        let conflict = store.recover_followups(&agent, "demo", &events).unwrap();
        assert!(conflict.partial);
        let turn = store.all_turns(session).unwrap()[0].id;
        assert_eq!(store.turn_items(turn).unwrap().len(), 2);
        events.swap(2, 5);
        let retry = store.recover_followups(&agent, "demo", &events).unwrap();
        assert_eq!(retry.inserted, 1);
        assert_eq!(
            store
                .recover_followups(&agent, "demo", &events)
                .unwrap()
                .inserted,
            0
        );
        assert!(matches!(
            store.turn_items(turn).unwrap()[1],
            crate::TurnItem::UserMessage { .. }
        ));
    }
}
