//! Where each registered agent keeps its sessions and how to build its adapter: the session
//! folders the shells (CLI, desktop) scan and the adapters they scan with.
//!
//! This is the only place that maps an [`AgentId`] to a concrete adapter, so adding an agent
//! means adding its adapter crate and one row to [`SOURCES`]. Identifiers and product names are
//! registered in `aj_ir`.
//!
//! Folders come from, in order of precedence: the agent's `AJ_<NAME>_ROOT` environment variable,
//! then the folders the user configured (passed in by the shells as [`FolderSettings`]; this
//! crate never reads `config.toml`), then the defaults. The rules are in [`folders`]; checking
//! what a folder holds is in [`check`].

pub mod check;
pub mod folders;
pub mod known_hosts;

use std::path::{Path, PathBuf};

use aj_adapter::{CompatReason, FolderSettings, SourceAdapter, SourceProbe};
use aj_adapter_antigravity::AntigravityAdapter;
use aj_adapter_claude::ClaudeAdapter;
use aj_adapter_codex::CodexAdapter;
use aj_adapter_dsh::DshAdapter;
use aj_adapter_opencode::OpenCodeAdapter;
use aj_adapter_workbuddy::WorkBuddyAdapter;
use aj_ir::AgentId;

pub use check::{check_folder, vet_folder, FolderCheck, FolderVerdict, FolderVet};
pub use folders::{ListedFolder, Refusal, RootOrigin, Skip};
pub use known_hosts::{discover_host_folders, DiscoveredHostFolder, KnownHost};

use folders::{normalize, Guard};

/// One agent's session source on this machine.
#[derive(Debug, Clone)]
pub struct SourceInfo {
    pub agent: AgentId,
    /// The environment variable that overrides every folder of this agent.
    pub env_var: &'static str,
    /// Every folder of the agent, read or not: the override first if set, then the defaults,
    /// then the configured ones.
    pub folders: Vec<ListedFolder>,
}

impl SourceInfo {
    /// The folders sessions are read from.
    pub fn roots(&self) -> impl Iterator<Item = &Path> {
        self.folders
            .iter()
            .filter(|f| f.is_read())
            .map(|f| f.path.as_path())
    }

    /// True when at least one of the folders read exists.
    pub fn detected(&self) -> bool {
        self.roots().any(|r| r.is_dir())
    }

    /// True when the environment variable replaces the configured and default folders.
    pub fn env_override(&self) -> bool {
        self.folders.iter().any(|f| f.origin == RootOrigin::Env)
    }
}

/// Builds an adapter from its session roots and Lantai's data directory.
type Build = fn(Vec<PathBuf>, &Path) -> Box<dyn SourceAdapter>;

/// How Lantai reads one registered agent.
struct Source {
    agent: AgentId,
    /// Environment variable whose value replaces all other roots.
    env: &'static str,
    default_roots: fn(home: &Path) -> Vec<PathBuf>,
    build: Build,
    /// Removes what the adapter keeps in Lantai's data directory for folders no longer read.
    prune: Option<fn(&[PathBuf], &Path)>,
}

/// Where Lantai keeps its copies of OpenCode's databases.
fn opencode_cache(data_dir: &Path) -> PathBuf {
    data_dir.join("cache").join("opencode")
}

/// Agents with an adapter, in display order.
const SOURCES: [Source; 6] = [
    Source {
        agent: AgentId::CLAUDE,
        env: "AJ_CLAUDE_ROOT",
        default_roots: |home| vec![home.join(".claude").join("projects")],
        build: |roots, _| Box::new(ClaudeAdapter::new(roots)),
        prune: None,
    },
    Source {
        agent: AgentId::CODEX,
        env: "AJ_CODEX_ROOT",
        default_roots: |home| {
            vec![
                home.join(".codex").join("sessions"),
                home.join(".codex").join("archived_sessions"),
            ]
        },
        build: |roots, _| Box::new(CodexAdapter::new(roots)),
        prune: None,
    },
    Source {
        agent: AgentId::ANTIGRAVITY,
        env: "AJ_ANTIGRAVITY_ROOT",
        default_roots: |home| {
            vec![
                home.join(".gemini").join("antigravity").join("brain"),
                home.join(".gemini").join("antigravity-ide").join("brain"),
            ]
        },
        build: |roots, _| Box::new(AntigravityAdapter::new(roots)),
        prune: None,
    },
    Source {
        agent: AgentId::DSH,
        env: "AJ_DSH_ROOT",
        default_roots: |home| vec![home.join(".dsh").join("sessions")],
        build: |roots, _| Box::new(DshAdapter::new(roots)),
        prune: None,
    },
    Source {
        agent: AgentId::WORKBUDDY,
        env: "AJ_WORKBUDDY_ROOT",
        default_roots: |home| vec![home.join(".workbuddy").join("projects")],
        build: |roots, _| Box::new(WorkBuddyAdapter::new(roots)),
        prune: None,
    },
    Source {
        agent: AgentId::OPENCODE,
        env: "AJ_OPENCODE_ROOT",
        // The directory holding `opencode.db`; OpenCode follows XDG on macOS too.
        default_roots: |home| match std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
            Some(d) => vec![PathBuf::from(d).join("opencode")],
            None => vec![home.join(".local").join("share").join("opencode")],
        },
        // OpenCode's databases are copied before they are opened; the copies live under `cache/`.
        build: |roots, data_dir| Box::new(OpenCodeAdapter::new(roots, &opencode_cache(data_dir))),
        prune: Some(|roots, data_dir| {
            OpenCodeAdapter::prune_cache(&opencode_cache(data_dir), roots)
        }),
    },
];

fn source(agent: &AgentId) -> Option<&'static Source> {
    SOURCES.iter().find(|s| s.agent == *agent)
}

fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_default()
}

/// A path's identity for comparisons: canonical where it exists, as written otherwise.
fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The guard for configured folders: no folder holding any agent's default folders or known
/// third-party host folders, nothing in or around Lantai's data directory.
pub(crate) fn guard(data_dir: &Path, home: &Path) -> Guard {
    let protected = SOURCES
        .iter()
        .flat_map(|s| (s.default_roots)(home))
        .chain(known_hosts::protected_paths(home));
    Guard::new(canonical, protected, data_dir)
}

pub(crate) fn info_with_home(
    src: &Source,
    folders: &FolderSettings,
    data_dir: &Path,
    home: &Path,
) -> SourceInfo {
    let env = std::env::var_os(src.env)
        .filter(|v| !v.is_empty())
        .map(|v| normalize(Path::new(&v), home));
    SourceInfo {
        agent: src.agent.clone(),
        env_var: src.env,
        folders: folders::resolve(
            env,
            folders,
            (src.default_roots)(home),
            home,
            &guard(data_dir, home),
        ),
    }
}

fn info(src: &Source, folders: &FolderSettings, data_dir: &Path) -> SourceInfo {
    info_with_home(src, folders, data_dir, &home())
}

/// Agent roster in display order, without resolving or probing any folder.
pub fn supported_agents() -> impl Iterator<Item = AgentId> {
    SOURCES.into_iter().map(|source| source.agent)
}

/// Every agent Lantai can read, in display order, with the folders `folders` configures.
pub fn all_sources(
    data_dir: &Path,
    folders: &dyn Fn(&AgentId) -> FolderSettings,
) -> Vec<SourceInfo> {
    SOURCES
        .iter()
        .map(|src| info(src, &folders(&src.agent), data_dir))
        .collect()
}

/// Whether Lantai has an adapter for this agent.
pub fn is_supported(agent: &AgentId) -> bool {
    source(agent).is_some()
}

/// Adapters for the agents that `include` accepts, reading the folders `folders` configures.
/// `data_dir` is Lantai's data directory; adapters that must copy their source before reading it
/// keep the copy under `cache/`, and copies of folders no longer read are removed here.
pub fn build_adapters(
    data_dir: &Path,
    folders: &dyn Fn(&AgentId) -> FolderSettings,
    include: impl Fn(&AgentId) -> bool,
) -> Vec<Box<dyn SourceAdapter>> {
    SOURCES
        .iter()
        .filter(|src| include(&src.agent))
        .map(|src| {
            let info = info(src, &folders(&src.agent), data_dir);
            let roots: Vec<PathBuf> = info.roots().map(Path::to_path_buf).collect();
            if let Some(prune) = src.prune {
                prune(&roots, data_dir);
            }
            (src.build)(roots, data_dir)
        })
        .collect()
}

/// A probe that failed (e.g. a database being written), as a probe result.
fn probe_or_failure(adapter: &dyn SourceAdapter) -> SourceProbe {
    adapter.probe().unwrap_or_else(|e| SourceProbe {
        reason: Some(CompatReason::ProbeFailed(format!("{e:#}"))),
        ..Default::default()
    })
}

/// Compatibility of each agent's local data, for the settings page. A probe that fails is
/// reported in the note instead of failing the listing.
pub fn probe_all(
    data_dir: &Path,
    folders: &dyn Fn(&AgentId) -> FolderSettings,
) -> Vec<(AgentId, SourceProbe)> {
    build_adapters(data_dir, folders, |_| true)
        .iter()
        .map(|a| (a.agent(), probe_or_failure(a.as_ref())))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: &AgentId) -> FolderSettings {
        FolderSettings::default()
    }

    #[test]
    fn every_source_is_registered_and_builds() {
        let data = Path::new("/nonexistent");
        let all = all_sources(data, &none);
        assert_eq!(all.len(), SOURCES.len());
        assert!(supported_agents().eq(all.iter().map(|s| s.agent.clone())));
        assert!(all.iter().all(|s| s.roots().next().is_some()));
        assert!(all.iter().all(|s| s.agent.registration().is_some()));
        let built = build_adapters(data, &none, |_| true);
        assert_eq!(built.len(), all.len());
        assert!(built.iter().zip(&all).all(|(a, s)| a.agent() == s.agent));
        assert!(build_adapters(data, &none, |_| false).is_empty());
        assert!(!is_supported(&AgentId::parse("x-mytool").unwrap()));
    }
}
