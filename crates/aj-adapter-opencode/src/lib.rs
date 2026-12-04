//! OpenCode session adapter (OpenCode 1.x storage).
//!
//! All knowledge about the OpenCode format lives in this crate only. Format findings come from
//! inspecting OpenCode 1.18 in 2026-11; see `docs/ADAPTERS.md`.
//!
//! Unlike the file-per-session agents, OpenCode keeps every session in one SQLite database
//! (`opencode.db`, WAL mode); a user may point Lantai at several such folders. The adapter copies
//! each database into a private cache before opening it, lists
//! one [`SourceFile`] per session with a content [`SourceFile::revision`], and reparses a whole
//! session whenever its revision changes (events are deduplicated by ID downstream).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use aj_adapter::{
    CompatReason, Compatibility, ParseOutput, SourceAdapter, SourceFile, SourceProbe,
};
use aj_ir::AgentId;
use anyhow::Result;
use rusqlite::Connection;

mod compat;
mod db;
mod map;
mod snapshot;

pub struct OpenCodeAdapter {
    /// One per folder holding `opencode.db`, normally just `~/.local/share/opencode`.
    stores: Vec<Store>,
}

/// One OpenCode database and its private copy.
struct Store {
    /// Directory holding `opencode.db`.
    root: PathBuf,
    /// Lantai-owned directory this database is copied into.
    cache_dir: PathBuf,
    /// Connection to the copy taken by the last `discover`, reused by `parse`.
    conn: Mutex<Option<Connection>>,
}

impl OpenCodeAdapter {
    /// `roots` are folders holding `opencode.db`. Each is copied into its own subfolder of
    /// `cache_dir`, so copies of different folders never overwrite each other.
    pub fn new(roots: Vec<PathBuf>, cache_dir: &Path) -> Self {
        let stores = roots
            .into_iter()
            .map(|root| Store {
                cache_dir: snapshot::cache_for(cache_dir, &root),
                root,
                conn: Mutex::new(None),
            })
            .collect();
        Self { stores }
    }

    /// Remove the copies in `cache_dir` that no folder in `roots` uses any more.
    pub fn prune_cache(cache_dir: &Path, roots: &[PathBuf]) {
        snapshot::prune(cache_dir, roots);
    }
}

impl Store {
    fn db_path(&self) -> PathBuf {
        self.root.join(snapshot::DB_FILE)
    }

    /// Copy the database (if it changed) and open the copy.
    fn refresh(&self) -> Result<Option<Connection>> {
        match snapshot::take(&self.root, &self.cache_dir)? {
            Some(copy) => Ok(Some(db::open(&copy)?)),
            None => Ok(None),
        }
    }

    /// Take a fresh copy for the connection used until the next refresh.
    fn reopen(&self) -> Result<()> {
        *self.conn.lock().unwrap_or_else(|e| e.into_inner()) = self.refresh()?;
        Ok(())
    }

    fn with_conn<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<Option<T>> {
        let mut guard = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            *guard = self.refresh()?;
        }
        match guard.as_ref() {
            Some(conn) => f(conn).map(Some),
            None => Ok(None),
        }
    }

    fn discover(&self) -> Result<Vec<SourceFile>> {
        // Every scan starts from a fresh copy.
        self.reopen()?;
        let path = self.db_path();
        let sessions = self.with_conn(db::sessions)?.unwrap_or_default();
        Ok(sessions
            .into_iter()
            .map(|s| SourceFile {
                path: path.clone(),
                size: 0,
                mtime: s.updated_ms / 1000,
                revision: Some(s.revision),
                source_session_id: s.id,
            })
            .collect())
    }

    /// `None` when there is no database to judge.
    fn probe(&self) -> Result<Option<SourceProbe>> {
        self.reopen()?;
        self.with_conn(|conn| Ok(compat::assess(&db::shape(conn)?)))
    }
}

impl SourceAdapter for OpenCodeAdapter {
    fn agent(&self) -> AgentId {
        AgentId::OPENCODE
    }

    /// A folder that fails (a database that keeps changing while it is copied, a file that is
    /// not a database) does not keep the other folders from being read; the error is returned
    /// only when no folder could be read.
    fn discover(&self) -> Result<Vec<SourceFile>> {
        let mut out = Vec::new();
        let mut failure = None;
        let mut read_any = false;
        for store in &self.stores {
            match store.discover() {
                Ok(files) => {
                    read_any = true;
                    out.extend(files);
                }
                Err(e) => {
                    failure.get_or_insert(e);
                }
            }
        }
        match failure {
            Some(e) if !read_any => Err(e),
            _ => Ok(out),
        }
    }

    fn parse(&self, file: &SourceFile, _from_offset: u64) -> Result<ParseOutput> {
        let mut out = ParseOutput::default();
        // A session belongs to the database its path names.
        if let Some(store) = self.stores.iter().find(|s| s.db_path() == file.path) {
            store.with_conn(|conn| {
                let Some(session) = db::session(conn, &file.source_session_id)? else {
                    return Ok(());
                };
                let messages = db::messages(conn, &session.id)?;
                let parts = db::parts(conn, &session.id)?;
                map::session_events(&session, &messages, &parts, &mut out);
                Ok(())
            })?;
        }
        // Always a whole-session parse; there is no byte offset to resume from.
        out.new_offset = 0;
        Ok(out)
    }

    /// As in `discover`, a folder that fails is reported (as a failed probe merged with the
    /// others) rather than failing the whole agent, unless no folder could be probed.
    fn probe(&self) -> Result<SourceProbe> {
        let mut probes = Vec::new();
        let mut failure = None;
        let mut probed_any = false;
        for store in &self.stores {
            match store.probe() {
                Ok(probe) => {
                    probed_any = true;
                    probes.extend(probe);
                }
                Err(e) => {
                    probes.push(SourceProbe {
                        compatibility: Compatibility::Unchecked,
                        versions: Vec::new(),
                        reason: Some(CompatReason::ProbeFailed(format!(
                            "{}: {e:#}",
                            store.root.display()
                        ))),
                    });
                    failure.get_or_insert(e);
                }
            }
        }
        match failure {
            Some(e) if !probed_any => Err(e),
            // No database anywhere: nothing to judge.
            _ => Ok(compat::merge(probes)),
        }
    }
}
