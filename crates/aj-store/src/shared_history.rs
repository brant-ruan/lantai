//! Redacted copies live outside active turns and point to the canonical turn or usage row.

use crate::Store;
use aj_ir::{AgentId, IrEvent};
use anyhow::Result;
use rusqlite::{params, OptionalExtension};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct SharedEvents {
    pub turns: BTreeMap<String, Vec<IrEvent>>,
    pub usage: BTreeMap<String, IrEvent>,
}

/// Shared activity grouped by the source's current daily slice.
#[derive(Debug)]
pub struct SharedSource {
    pub session_id: i64,
    pub slice_id: i64,
    pub title: Option<String>,
    pub date: String,
    pub start: chrono::DateTime<chrono::Utc>,
    pub project_id: Option<i64>,
    pub turns: Vec<i64>,
    pub snapshots: Vec<i64>,
}

impl Store {
    /// Resolve canonical links at read time, including nested forks and ignored slices.
    pub fn shared_sources(&self, session: i64) -> Result<Vec<SharedSource>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT s.id, sds.id, COALESCE(s.title, s.fallback_title), sds.local_date,
                    sds.slice_start_at, {}, t.turn_index, h.original_usage_id IS NOT NULL
             FROM shared_history h
             LEFT JOIN token_usage u ON u.id=h.original_usage_id
             JOIN turns t ON t.id=COALESCE(h.original_turn_id, u.turn_id)
             JOIN sessions s ON s.id=t.session_id
             JOIN session_daily_slices sds ON sds.session_id=s.id
                AND t.turn_index BETWEEN sds.start_turn_index AND sds.end_turn_index
             WHERE h.session_id=?1
             ORDER BY sds.slice_start_at, sds.id, t.turn_index",
            crate::sql::SLICE_PROJECT
        ))?;
        let mut rows = stmt.query([session])?;
        let mut sources = Vec::<SharedSource>::new();
        while let Some(row) = rows.next()? {
            let slice_id = row.get(1)?;
            if sources.last().is_none_or(|s| s.slice_id != slice_id) {
                sources.push(SharedSource {
                    session_id: row.get(0)?,
                    slice_id,
                    title: row.get(2)?,
                    date: row.get(3)?,
                    start: crate::sql::parse_ts(&row.get::<_, String>(4)?)?,
                    project_id: row.get(5)?,
                    turns: Vec::new(),
                    snapshots: Vec::new(),
                });
            }
            let source = sources.last_mut().unwrap();
            let index = row.get(6)?;
            if row.get::<_, bool>(7)? {
                source.snapshots.push(index);
            } else {
                source.turns.push(index);
            }
        }
        Ok(sources)
    }

    /// An append may extend the last shared turn. Parse it with its opening
    /// when no active turn exists to receive that tail.
    pub fn only_shared_turns(&self, agent: &AgentId, child: &str) -> Result<bool> {
        Ok(self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sessions s
             WHERE s.agent=?1 AND s.source_session_id=?2
             AND EXISTS(SELECT 1 FROM shared_history h WHERE h.session_id=s.id
                        AND h.original_turn_id IS NOT NULL)
             AND NOT EXISTS(SELECT 1 FROM turns t WHERE t.session_id=s.id))",
            params![agent.as_str(), child],
            |row| row.get(0),
        )?)
    }

    pub fn pending_history(&self, agent: &AgentId) -> Result<Vec<(String, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.parent_session_id,s.source_session_id FROM pending_history h
             JOIN sessions s ON s.id=h.session_id
             WHERE s.agent=?1 AND s.parent_session_id IS NOT NULL",
        )?;
        let rows = stmt.query_map([agent.as_str()], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn finish_history_check(&self, agent: &AgentId, child: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM pending_history WHERE session_id=(
               SELECT id FROM sessions WHERE agent=?1 AND source_session_id=?2)",
            params![agent.as_str(), child],
        )?;
        Ok(())
    }

    pub fn shared_events(&self, agent: &AgentId, child: &str) -> Result<SharedEvents> {
        let mut stmt = self.conn.prepare(
            "SELECT h.source_event_id,h.original_usage_id IS NOT NULL,h.events_json
             FROM sessions s JOIN shared_history h ON s.id=h.session_id
             WHERE s.agent=?1 AND s.source_session_id=?2",
        )?;
        let mut rows = stmt.query(params![agent.as_str(), child])?;
        let mut saved = SharedEvents::default();
        while let Some(row) = rows.next()? {
            let json: String = row.get(2)?;
            if row.get::<_, bool>(1)? {
                saved
                    .usage
                    .insert(row.get(0)?, serde_json::from_str(&json)?);
            } else {
                saved
                    .turns
                    .insert(row.get(0)?, serde_json::from_str(&json)?);
            }
        }
        Ok(saved)
    }

    pub(super) fn archive_turn(&self, child: i64, original: i64, events: &[IrEvent]) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO shared_history(session_id,source_event_id,original_turn_id,events_json)
             SELECT ?1,source_event_id,id,?3 FROM turns WHERE id=?2 AND session_id<>?1",
            params![child, original, serde_json::to_string(events)?],
        )?;
        Ok(())
    }

    pub(super) fn archive_usage(&self, child: i64, original: i64, event: &IrEvent) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO shared_history(session_id,source_event_id,original_usage_id,events_json)
             SELECT ?1,source_event_id,id,?3 FROM token_usage WHERE id=?2 AND session_id<>?1",
            params![child, original, serde_json::to_string(event)?],
        )?;
        Ok(())
    }

    /// When a parent becomes a copy itself, move references before deleting its active rows.
    pub(super) fn redirect_original(&self, old: i64, new: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE shared_history SET original_turn_id=?2 WHERE original_turn_id=?1",
            params![old, new],
        )?;
        self.conn.execute(
            "UPDATE shared_history SET original_usage_id=(
               SELECT dst.id FROM token_usage src
               JOIN token_usage dst ON dst.source_event_id=src.source_event_id
               WHERE src.id=original_usage_id AND dst.turn_id=?2)
             WHERE original_usage_id IN (SELECT id FROM token_usage WHERE turn_id=?1)",
            params![old, new],
        )?;
        Ok(())
    }

    /// Schema 16 could have removed the active copy. Only recover adapter-verified
    /// groups absent from the child and still represented along the recorded lineage.
    pub fn restore_shared_events(
        &self,
        agent: &AgentId,
        child: &str,
        events: &SharedEvents,
        rebased: bool,
    ) -> Result<usize> {
        // A parent never ingested (e.g. outside the backfill range) cannot have absorbed the
        // child's turns before the upgrade, so there is nothing to restore.
        let Some((cid, pid)) = self
            .conn
            .query_row(
                "SELECT c.id,p.id FROM sessions c JOIN sessions p ON c.agent=p.agent
                  AND c.parent_session_id=p.source_session_id
                 WHERE c.agent=?1 AND c.source_session_id=?2",
                params![agent.as_str(), child],
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
            )
            .optional()?
        else {
            return Ok(0);
        };
        let mut count = 0;
        let mut stmt = self.conn.prepare(&format!(
            "{} SELECT t.id FROM turns t
             WHERE t.session_id IN (SELECT id FROM lineage) AND t.session_id<>?1
               AND t.source_event_id=?3 AND t.user_prompt=?4 AND (?5 OR t.started_at=?6)
               AND NOT EXISTS (SELECT 1 FROM turns WHERE session_id=?1 AND source_event_id=?3)
             ORDER BY t.session_id=?2 DESC LIMIT 1",
            crate::forks::LINEAGE
        ))?;
        for (key, group) in &events.turns {
            let Some(IrEvent::TurnStart {
                user_prompt,
                timestamp,
                ..
            }) = group.first()
            else {
                continue;
            };
            let target = stmt
                .query_row(
                    params![
                        cid,
                        pid,
                        key,
                        user_prompt,
                        rebased,
                        crate::sql::ts(*timestamp)
                    ],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(id) = target {
                self.archive_turn(cid, id, group)?;
                count += 1;
            }
        }
        for (key, event) in &events.usage {
            let IrEvent::TokenUsage { usage, model, .. } = event else {
                continue;
            };
            let target = self
                .conn
                .query_row(
                    "SELECT id FROM token_usage WHERE session_id=?2 AND source_event_id=?3
                     AND model IS ?4 AND input_tokens=?5 AND output_tokens=?6
                     AND cache_read_tokens=?7 AND cache_write_tokens=?8
                     AND NOT EXISTS(SELECT 1 FROM token_usage
                                    WHERE session_id=?1 AND source_event_id=?3)",
                    params![
                        cid,
                        pid,
                        key,
                        model,
                        usage.input_tokens as i64,
                        usage.output_tokens as i64,
                        usage.cache_read_tokens as i64,
                        usage.cache_write_tokens as i64,
                    ],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(id) = target {
                self.archive_usage(cid, id, event)?;
                count += 1;
            }
        }
        Ok(count)
    }
}
