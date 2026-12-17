//! Locate candidate forks and remove only activity verified in a surviving ancestor.

use crate::{IgnoreState, Store};
use aj_ir::AgentId;
use anyhow::Result;
use rusqlite::{params, OptionalExtension};

pub type TurnRef = (i64, i64); // slice ID and stable turn index

#[derive(Default)]
pub struct ForkRepair {
    pub session: i64,
    pub redirects: Vec<(TurnRef, TurnRef)>,
}

// Parents may have been repaired in a previous scan. Follow their recorded ancestry,
// using UNION to terminate even for a malformed cycle.
pub(super) const LINEAGE: &str = "WITH RECURSIVE lineage(id,parent) AS (
 SELECT id,parent_session_id FROM sessions WHERE id=?2
 UNION SELECT s.id,s.parent_session_id FROM sessions s JOIN lineage l
 ON s.source_session_id=l.parent WHERE s.agent=(SELECT agent FROM sessions WHERE id=?1)
)";

impl Store {
    pub fn fork_candidates(
        &self,
        agent: &AgentId,
        declared: bool,
    ) -> Result<Vec<(String, String)>> {
        let sql = if declared {
            format!("WITH RECURSIVE ancestors(child,id,parent) AS (
             SELECT c.id,p.id,p.parent_session_id FROM sessions c JOIN sessions p
               ON c.agent=p.agent AND c.parent_session_id=p.source_session_id WHERE c.agent=?1
             UNION SELECT a.child,p.id,p.parent_session_id FROM ancestors a JOIN sessions p
               ON p.source_session_id=a.parent AND p.agent=?1)
             SELECT DISTINCT c.parent_session_id,c.source_session_id FROM ancestors a JOIN sessions c ON c.id=a.child
             WHERE EXISTS (SELECT 1 FROM turns x JOIN turns y ON x.source_event_id=y.source_event_id
                 AND x.user_prompt=y.user_prompt WHERE x.session_id=c.id AND y.session_id=a.id)
             OR EXISTS (SELECT 1 FROM token_usage x JOIN token_usage y ON {}
                 WHERE x.session_id=c.id AND y.session_id=a.id)", same_usage("x", "y"))
        } else {
            "WITH openings AS MATERIALIZED (
               SELECT s.id, s.source_session_id AS source, t.source_event_id AS event, t.started_at
               FROM sessions s JOIN turns t ON t.session_id=s.id WHERE s.agent=?1
             )
             SELECT DISTINCT a.source,b.source FROM openings a JOIN openings b
               ON a.event=b.event AND a.started_at=b.started_at AND a.id<b.id"
                .to_owned()
        };
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([agent.as_str()], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// A reset may append copies after surviving turns. Match native IDs, never positions.
    pub fn remove_copied_turns(
        &self,
        agent: &AgentId,
        parent: &str,
        child: &str,
        events: &crate::SharedEvents,
        rewritten_times: bool,
    ) -> Result<Option<ForkRepair>> {
        let tx = &self.conn;
        anyhow::ensure!(!tx.is_autocommit(), "fork repair requires a transaction");
        let ids = tx
            .query_row(
                "SELECT p.id,c.id FROM sessions p JOIN sessions c ON p.agent=c.agent
             WHERE p.agent=?1 AND p.source_session_id=?2 AND c.source_session_id=?3 AND p.id<>c.id
               AND (c.parent_session_id IS NULL OR c.parent_session_id=?2)
               AND p.parent_session_id IS NOT ?3",
                params![agent.as_str(), parent, child],
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
            )
            .optional()?;
        let Some((pid, cid)) = ids else {
            return Ok(None);
        };
        let mut repair = ForkRepair {
            session: cid,
            ..Default::default()
        };
        if let Some((event, snapshot)) = events.usage.first_key_value() {
            let pair = tx
                .query_row(
                    &format!(
                        "SELECT c.id,p.id FROM token_usage c JOIN token_usage p ON {}
                         WHERE c.session_id=?1 AND p.session_id=?2 AND c.source_event_id=?3",
                        same_usage("c", "p")
                    ),
                    params![cid, pid, event],
                    |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
                )
                .optional()?;
            let Some((old, new)) = pair else {
                return Ok(None);
            };
            self.archive_usage(cid, new, snapshot)?;
            tx.execute(
                "UPDATE shared_history SET original_usage_id=?2 WHERE original_usage_id=?1",
                params![old, new],
            )?;
            tx.execute("DELETE FROM token_usage WHERE id=?1", [old])?;
            return Ok(Some(repair));
        }
        let mut originals = Vec::new();
        let mut stmt = tx.prepare(&format!("{LINEAGE} {MATCH_TURN}"))?;
        let mut copied = Vec::new();
        for (event, group) in &events.turns {
            let found = stmt
                .query_row(
                    params![cid, pid, event, child, parent, rewritten_times],
                    |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            (r.get(1)?, r.get(2)?),
                            (r.get(3)?, r.get(4)?),
                            r.get::<_, IgnoreState>(5)?,
                            r.get::<_, i64>(6)?,
                        ))
                    },
                )
                .optional()?;
            if let Some((id, from, to, state, original)) = found {
                originals.push((id, original, group));
                copied.push((id, from.0, state));
                repair.redirects.push((from, to));
            }
        }
        if copied.is_empty() {
            return Ok(None);
        }
        let mut invalidate = Vec::new();
        for slice in self.slices_for_session(cid)? {
            let affected = copied.iter().filter(|(_, s, _)| *s == slice.id).count();
            if affected == 0 {
                continue;
            }
            invalidate.push(slice.id);
            let same_ignore = slice.ignore_state == IgnoreState::Ignored
                && copied
                    .iter()
                    .filter(|(_, s, _)| *s == slice.id)
                    .all(|(_, _, state)| *state == IgnoreState::Ignored);
            if (!same_ignore && slice.ignore_state != IgnoreState::Inherit)
                || slice.project_id_override.is_some()
            {
                let count: i64 = tx.query_row(
                    "SELECT COUNT(*) FROM turns WHERE session_id=?1 AND turn_index BETWEEN ?2 AND ?3",
                    params![cid, slice.start_turn_index, slice.end_turn_index],
                    |r| r.get(0),
                )?;
                if count == affected as i64 {
                    return Ok(None);
                }
            }
        }
        for (id, original, group) in originals {
            self.archive_turn(cid, original, group)?;
            self.redirect_original(id, original)?;
            tx.execute("DELETE FROM turns WHERE id=?1", [id])?;
        }
        // Incremental digests can otherwise reuse a removed prefix at the same end index.
        for slice in invalidate {
            tx.execute("DELETE FROM slice_digests WHERE slice_id=?1", [slice])?;
            tx.execute("DELETE FROM digest_chunks WHERE slice_id=?1", [slice])?;
        }
        let title = self
            .all_turns(cid)?
            .iter()
            .map(|t| crate::ingest::fallback_title(&t.user_prompt))
            .find(|s| !s.is_empty());
        tx.execute(
            "UPDATE sessions SET parent_session_id=?2, fallback_title=?3,
            first_active_at=(SELECT MIN(started_at) FROM turns WHERE session_id=?1),
            last_active_at=(SELECT MAX(ended_at) FROM turns WHERE session_id=?1) WHERE id=?1",
            params![cid, parent, title],
        )?;
        Ok(Some(repair))
    }
}

/// The same usage snapshot in two token_usage rows aliased `a` and `b`.
fn same_usage(a: &str, b: &str) -> String {
    format!(
        "{a}.source_event_id={b}.source_event_id AND {a}.model IS {b}.model
         AND {a}.input_tokens={b}.input_tokens AND {a}.output_tokens={b}.output_tokens
         AND {a}.cache_read_tokens={b}.cache_read_tokens AND {a}.cache_write_tokens={b}.cache_write_tokens"
    )
}

// Require stored activity to be covered even after file rewrites. Only adapter-verified
// timestamp rebasing permits different times. Prefer the immediate parent if still present.
const MATCH_TURN:&str="
 SELECT c.id,cs.id,c.turn_index,ps.id,p.turn_index,ps.ignore_state,p.id
 FROM turns c JOIN turns p ON p.source_event_id=c.source_event_id AND p.user_prompt=c.user_prompt
 JOIN session_daily_slices cs ON cs.session_id=c.session_id AND c.turn_index BETWEEN cs.start_turn_index AND cs.end_turn_index
 JOIN session_daily_slices ps ON ps.session_id=p.session_id AND p.turn_index BETWEEN ps.start_turn_index AND ps.end_turn_index
 WHERE c.session_id=?1 AND p.session_id IN (SELECT id FROM lineage) AND p.session_id<>?1 AND c.source_event_id=?3
   AND (?6 OR (p.started_at=c.started_at AND p.ended_at=c.ended_at))
   AND NOT EXISTS (
     SELECT source_event_id,iif(?6,NULL,timestamp),item_type,tool_kind,tool_name,is_error,added,removed,
            replace(text,?4,?5),replace(target,?4,?5),replace(summary,?4,?5),replace(output_summary,?4,?5)
     FROM turn_items WHERE turn_id=c.id
     EXCEPT
     SELECT source_event_id,iif(?6,NULL,timestamp),item_type,tool_kind,tool_name,is_error,added,removed,
            text,target,summary,output_summary FROM turn_items WHERE turn_id=p.id)
   AND NOT EXISTS (
     SELECT source_event_id,iif(?6,NULL,timestamp),model,input_tokens,output_tokens,cache_read_tokens,cache_write_tokens
     FROM token_usage WHERE turn_id=c.id
     EXCEPT
     SELECT source_event_id,iif(?6,NULL,timestamp),model,input_tokens,output_tokens,cache_read_tokens,cache_write_tokens
     FROM token_usage WHERE turn_id=p.id)
 ORDER BY p.session_id=?2 DESC LIMIT 1";
