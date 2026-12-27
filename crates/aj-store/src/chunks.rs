//! Cached intermediate summaries: part digests for long slices, and project briefs for oversized days.
//!
//! A slice that is too long for one request is summarized part by part. Keeping the
//! part digests means that when a session grows, only its last part is redone.
//! A project condensed into task clusters before the daily report is cached by
//! `(local_date, project, language)` and reused while that project's digests are unchanged.
//! Both are kept per report language, so writing in one language keeps the other's.

use anyhow::Result;
use rusqlite::params;

use crate::Store;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkDigestRow {
    pub start_turn_index: i64,
    pub end_turn_index: i64,
    /// Hash of everything that went into the request for this part.
    pub input_hash: String,
    pub digest_json: String,
    /// Report language the part digest is written in.
    pub language: String,
    /// Engine that wrote the part digest (`None` before schema 12).
    pub engine: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectBriefRow {
    pub project: String,
    pub input_hash: String,
    /// The task clusters, as JSON.
    pub clusters_json: String,
    /// Report language the clusters are written in.
    pub language: String,
    /// Engine that wrote the clusters (`None` before schema 12).
    pub engine: Option<String>,
}

impl Store {
    /// The cached parts of a slice written in `language`.
    pub fn chunk_digests(&self, slice_id: i64, language: &str) -> Result<Vec<ChunkDigestRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT start_turn_index, end_turn_index, input_hash, digest_json, language, engine
             FROM digest_chunks WHERE slice_id = ?1 AND language = ?2 ORDER BY start_turn_index",
        )?;
        let rows = stmt
            .query_map(params![slice_id, language], |r| {
                Ok(ChunkDigestRow {
                    start_turn_index: r.get(0)?,
                    end_turn_index: r.get(1)?,
                    input_hash: r.get(2)?,
                    digest_json: r.get(3)?,
                    language: r.get(4)?,
                    engine: r.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// Replace the cached parts of a slice in `language` with the given set (empty clears them);
    /// parts in other languages are kept. Every chunk must be in `language`.
    pub fn replace_chunk_digests(
        &self,
        slice_id: i64,
        language: &str,
        chunks: &[ChunkDigestRow],
    ) -> Result<()> {
        anyhow::ensure!(
            chunks.iter().all(|c| c.language == language),
            "part digests in another language than {language}"
        );
        self.atomic(|store| {
            let tx = &store.conn;
            tx.execute(
                "DELETE FROM digest_chunks WHERE slice_id = ?1 AND language = ?2",
                params![slice_id, language],
            )?;
            for c in chunks {
                tx.execute(
                    "INSERT INTO digest_chunks
                   (slice_id, start_turn_index, end_turn_index, input_hash, digest_json, language,
                    engine)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        slice_id,
                        c.start_turn_index,
                        c.end_turn_index,
                        c.input_hash,
                        c.digest_json,
                        c.language,
                        c.engine
                    ],
                )?;
            }
            Ok(())
        })
    }

    /// The day's cached project briefs written in `language`.
    pub fn project_briefs(&self, local_date: &str, language: &str) -> Result<Vec<ProjectBriefRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT project, input_hash, clusters_json, language, engine
             FROM project_briefs WHERE local_date = ?1 AND language = ?2 ORDER BY project",
        )?;
        let rows = stmt
            .query_map(params![local_date, language], |r| {
                Ok(ProjectBriefRow {
                    project: r.get(0)?,
                    input_hash: r.get(1)?,
                    clusters_json: r.get(2)?,
                    language: r.get(3)?,
                    engine: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// Number of cached project briefs in `language` for days in an optional inclusive date range.
    pub fn count_project_briefs(
        &self,
        language: &str,
        since: Option<&str>,
        until: Option<&str>,
    ) -> Result<u64> {
        let n: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM project_briefs
             WHERE language = ?1 AND (?2 IS NULL OR local_date >= ?2)
               AND (?3 IS NULL OR local_date <= ?3)",
            params![language, since, until],
            |r| r.get(0),
        )?;
        Ok(n as u64)
    }

    pub fn save_project_brief(&self, local_date: &str, brief: &ProjectBriefRow) -> Result<()> {
        self.conn.execute(
            "INSERT INTO project_briefs
               (local_date, project, input_hash, clusters_json, language, engine)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(local_date, project, language) DO UPDATE SET
               input_hash = excluded.input_hash,
               clusters_json = excluded.clusters_json,
               engine = excluded.engine",
            params![
                local_date,
                brief.project,
                brief.input_hash,
                brief.clusters_json,
                brief.language,
                brief.engine
            ],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NewSlice;
    use aj_ir::{AgentId, IrEvent};

    #[test]
    fn chunks_are_replaced_as_a_set_and_follow_their_slice() {
        let store = Store::open_in_memory().unwrap();
        let at = "2026-11-16T01:00:00Z".parse().unwrap();
        let events = vec![IrEvent::TurnStart {
            source_event_id: "u1".into(),
            timestamp: at,
            user_prompt: "hello".into(),
        }];
        let sid = store
            .ingest(&AgentId::CLAUDE, "s1", &events)
            .unwrap()
            .session_id;
        let slice = NewSlice {
            local_date: "2026-11-16".into(),
            start_turn_index: 0,
            end_turn_index: 0,
            slice_start_at: at,
            slice_end_at: at,
            active_minutes: 1,
            active_intervals_json: "[]".into(),
            files_modified_json: "[]".into(),
        };
        store.replace_slices(sid, &[slice]).unwrap();
        let slice_id = store.slices_for_session(sid).unwrap()[0].id;

        let chunk_in = |language: &str, start, end, hash: &str| ChunkDigestRow {
            start_turn_index: start,
            end_turn_index: end,
            input_hash: hash.into(),
            digest_json: "{}".into(),
            language: language.into(),
            engine: Some("mock".into()),
        };
        let chunk = |start, end, hash: &str| chunk_in("en", start, end, hash);
        store
            .replace_chunk_digests(slice_id, "en", &[chunk(0, 4, "a"), chunk(5, 9, "b")])
            .unwrap();
        let zh = chunk_in("zh-Hans", 0, 9, "z");
        store
            .replace_chunk_digests(slice_id, "zh-Hans", std::slice::from_ref(&zh))
            .unwrap();
        store
            .replace_chunk_digests(slice_id, "en", &[chunk(0, 4, "a"), chunk(5, 12, "c")])
            .unwrap();
        // Each language's set is replaced on its own.
        let rows = store.chunk_digests(slice_id, "en").unwrap();
        assert_eq!(rows, vec![chunk(0, 4, "a"), chunk(5, 12, "c")]);
        assert_eq!(store.chunk_digests(slice_id, "zh-Hans").unwrap(), vec![zh]);
        // A part in another language than the one replaced is refused.
        assert!(store
            .replace_chunk_digests(slice_id, "en", &[chunk_in("zh-Hans", 0, 1, "x")])
            .is_err());

        // Deleting the slice removes its parts.
        store.replace_slices(sid, &[]).unwrap();
        assert!(store.chunk_digests(slice_id, "en").unwrap().is_empty());
        assert!(store.chunk_digests(slice_id, "zh-Hans").unwrap().is_empty());
    }

    #[test]
    fn project_briefs_upsert_and_filter_by_date_and_language() {
        let store = Store::open_in_memory().unwrap();
        let brief_in = |language: &str, project: &str, hash: &str, text: &str| ProjectBriefRow {
            project: project.into(),
            input_hash: hash.into(),
            clusters_json: text.into(),
            language: language.into(),
            engine: Some(format!("engine-{hash}")),
        };
        let brief = |project: &str, hash: &str, text: &str| brief_in("en", project, hash, text);
        let zh = brief_in("zh-Hans", "alpha", "z1", "- 中文");
        store.save_project_brief("2026-11-16", &zh).unwrap();
        store
            .save_project_brief("2026-11-16", &brief("alpha", "h1", "- old"))
            .unwrap();
        store
            .save_project_brief("2026-11-16", &brief("beta", "h2", "- beta"))
            .unwrap();
        store
            .save_project_brief("2026-11-15", &brief("alpha", "h0", "- yesterday"))
            .unwrap();
        // Updating the same (date, project, language) replaces hash and text in place.
        store
            .save_project_brief("2026-11-16", &brief("alpha", "h3", "- new"))
            .unwrap();

        assert_eq!(
            store.project_briefs("2026-11-16", "en").unwrap(),
            vec![brief("alpha", "h3", "- new"), brief("beta", "h2", "- beta"),]
        );
        assert_eq!(
            store.project_briefs("2026-11-15", "en").unwrap(),
            vec![brief("alpha", "h0", "- yesterday")]
        );
        // The other language's brief for the same day and project is kept.
        assert_eq!(
            store.project_briefs("2026-11-16", "zh-Hans").unwrap(),
            vec![zh]
        );
        assert_eq!(
            store
                .count_project_briefs("en", Some("2026-11-16"), None)
                .unwrap(),
            2
        );
    }
}
