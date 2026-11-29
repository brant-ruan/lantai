//! Where each registered agent keeps its sessions and how to build its adapter: the session
//! roots the shells (CLI, desktop) scan and the adapters they scan with.
//!
//! This is the only place that maps an [`AgentId`] to a concrete adapter, so adding an agent
//! means adding its adapter crate and one row to [`SOURCES`]. Identifiers and product names are
//! registered in `aj_ir`.
//!
//! Roots come from, in order of precedence: the agent's `AJ_<NAME>_ROOT` environment variable,
//! then the folders the user configured (passed in by the shells as [`FolderSettings`]; this
//! crate never reads `config.toml`), then the defaults. [`resolve_roots`] is the pure rule.

use std::path::{Path, PathBuf};

use aj_adapter::{CompatReason, Compatibility, SourceAdapter, SourceProbe};
use aj_adapter_antigravity::AntigravityAdapter;
use aj_adapter_claude::ClaudeAdapter;
use aj_adapter_codex::CodexAdapter;
use aj_adapter_dsh::DshAdapter;
use aj_adapter_opencode::OpenCodeAdapter;
use aj_adapter_workbuddy::WorkBuddyAdapter;
use aj_ir::{AgentId, IrEvent};
use anyhow::{Context, Result};

/// Folders the user configured for one agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderSettings {
    /// Extra session folders, absolute or starting with `~/`.
    pub roots: Vec<PathBuf>,
    /// Whether the agent's default folders are read as well.
    pub include_default: bool,
}

impl Default for FolderSettings {
    fn default() -> Self {
        Self {
            roots: Vec::new(),
            include_default: true,
        }
    }
}

/// Where an effective session folder comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootOrigin {
    /// The agent's `AJ_<NAME>_ROOT` environment variable (replaces everything else).
    Env,
    /// Added by the user in the configuration.
    Config,
    /// The agent's default location.
    Default,
}

impl RootOrigin {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Env => "env",
            Self::Config => "config",
            Self::Default => "default",
        }
    }
}

/// One folder an agent's sessions are read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRoot {
    pub path: PathBuf,
    pub origin: RootOrigin,
}

/// One agent's session source on this machine.
#[derive(Debug, Clone)]
pub struct SourceInfo {
    pub agent: AgentId,
    /// The environment variable that overrides every folder of this agent.
    pub env_var: &'static str,
    /// The folders read, in order: defaults first, then configured ones (or the override alone).
    pub roots: Vec<SourceRoot>,
    /// The agent's default folders, whether or not they are read.
    pub default_roots: Vec<PathBuf>,
}

impl SourceInfo {
    /// True when at least one of the session directories exists.
    pub fn detected(&self) -> bool {
        self.roots.iter().any(|r| r.path.is_dir())
    }

    /// True when the environment variable replaces the configured and default folders.
    pub fn env_override(&self) -> bool {
        self.roots.iter().any(|r| r.origin == RootOrigin::Env)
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
}

/// Agents with an adapter, in display order.
const SOURCES: [Source; 6] = [
    Source {
        agent: AgentId::CLAUDE,
        env: "AJ_CLAUDE_ROOT",
        default_roots: |home| vec![home.join(".claude").join("projects")],
        build: |roots, _| Box::new(ClaudeAdapter::new(roots)),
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
    },
    Source {
        agent: AgentId::DSH,
        env: "AJ_DSH_ROOT",
        default_roots: |home| vec![home.join(".dsh").join("sessions")],
        build: |roots, _| Box::new(DshAdapter::new(roots)),
    },
    Source {
        agent: AgentId::WORKBUDDY,
        env: "AJ_WORKBUDDY_ROOT",
        default_roots: |home| vec![home.join(".workbuddy").join("projects")],
        build: |roots, _| Box::new(WorkBuddyAdapter::new(roots)),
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
        build: |roots, data_dir| {
            Box::new(OpenCodeAdapter::new(
                roots,
                &data_dir.join("cache").join("opencode"),
            ))
        },
    },
];

fn source(agent: &AgentId) -> Option<&'static Source> {
    SOURCES.iter().find(|s| s.agent == *agent)
}

fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_default()
}

/// `~` or `~/…` relative to `home`; anything else as is.
pub fn expand_home(path: &Path, home: &Path) -> PathBuf {
    match path.strip_prefix("~") {
        Ok(rest) => home.join(rest),
        Err(_) => path.to_path_buf(),
    }
}

/// The folders to read for one agent: the environment override alone if set; otherwise the
/// defaults (unless excluded) followed by the configured folders, each folder once.
pub fn resolve_roots(
    env: Option<PathBuf>,
    folders: &FolderSettings,
    defaults: Vec<PathBuf>,
    home: &Path,
) -> Vec<SourceRoot> {
    if let Some(path) = env {
        return vec![SourceRoot {
            path,
            origin: RootOrigin::Env,
        }];
    }
    let defaults = defaults
        .into_iter()
        .filter(|_| folders.include_default)
        .map(|path| SourceRoot {
            path,
            origin: RootOrigin::Default,
        });
    let configured = folders.roots.iter().map(|r| SourceRoot {
        path: expand_home(r, home),
        origin: RootOrigin::Config,
    });
    let mut out: Vec<SourceRoot> = Vec::new();
    for root in defaults.chain(configured) {
        if !out.iter().any(|r| r.path == root.path) {
            out.push(root);
        }
    }
    out
}

fn info(src: &Source, folders: &FolderSettings) -> SourceInfo {
    let home = home();
    let default_roots = (src.default_roots)(&home);
    let env = std::env::var_os(src.env)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    SourceInfo {
        agent: src.agent.clone(),
        env_var: src.env,
        roots: resolve_roots(env, folders, default_roots.clone(), &home),
        default_roots,
    }
}

/// Every agent Lantai can read, in display order, with the folders `folders` configures.
pub fn all_sources(folders: &dyn Fn(&AgentId) -> FolderSettings) -> Vec<SourceInfo> {
    SOURCES
        .iter()
        .map(|src| info(src, &folders(&src.agent)))
        .collect()
}

/// Whether Lantai has an adapter for this agent.
pub fn is_supported(agent: &AgentId) -> bool {
    source(agent).is_some()
}

/// Adapters for the agents that `include` accepts, reading the folders `folders` configures.
/// `data_dir` is Lantai's data directory; adapters that must copy their source before reading it
/// keep the copy under `cache/`.
pub fn build_adapters(
    data_dir: &Path,
    folders: &dyn Fn(&AgentId) -> FolderSettings,
    include: impl Fn(&AgentId) -> bool,
) -> Vec<Box<dyn SourceAdapter>> {
    SOURCES
        .iter()
        .filter(|src| include(&src.agent))
        .map(|src| {
            let roots = info(src, &folders(&src.agent)).roots;
            (src.build)(roots.into_iter().map(|r| r.path).collect(), data_dir)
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

/// What one folder holds, read with one agent's adapter alone.
#[derive(Debug, Clone, Default)]
pub struct FolderCheck {
    pub exists: bool,
    /// Sessions the adapter finds in the folder.
    pub sessions: usize,
    /// Whether a sample of those sessions parses into events other than unknown records;
    /// `None` without sessions.
    pub recognized: Option<bool>,
    /// The adapter's version check of the folder.
    pub probe: SourceProbe,
}

/// The verdict shown next to a folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderVerdict {
    /// Sessions in a format Lantai reads.
    Ok,
    /// The folder does not exist.
    Missing,
    /// No sessions of this agent (yet); perhaps the wrong folder.
    NoSessions,
    /// Files were found but do not read as this agent's sessions.
    Unrecognized,
    /// The agent's data is in a version or layout the adapter does not read.
    Unsupported,
}

impl FolderVerdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Missing => "missing",
            Self::NoSessions => "noSessions",
            Self::Unrecognized => "unrecognized",
            Self::Unsupported => "unsupported",
        }
    }
}

impl FolderCheck {
    pub fn verdict(&self) -> FolderVerdict {
        if !self.exists {
            FolderVerdict::Missing
        } else if self.probe.compatibility == Compatibility::Unsupported {
            FolderVerdict::Unsupported
        } else if self.sessions == 0 {
            FolderVerdict::NoSessions
        } else if self.recognized == Some(false) {
            FolderVerdict::Unrecognized
        } else {
            FolderVerdict::Ok
        }
    }
}

/// Recently modified sessions considered for the sample, and how many of them are parsed.
const SAMPLE_CANDIDATES: usize = 5;
const SAMPLE_PARSED: usize = 3;

/// Check whether `folder` looks like `agent`'s sessions: read it with that agent's adapter alone,
/// count its sessions and parse a few small recent ones (nothing is stored). `~/` is expanded.
pub fn check_folder(agent: &AgentId, folder: &Path, data_dir: &Path) -> Result<FolderCheck> {
    let src = source(agent)
        .with_context(|| format!("Lantai cannot read {} yet", agent.product_name()))?;
    let folder = expand_home(folder, &home());
    if !folder.is_dir() {
        return Ok(FolderCheck::default());
    }
    let adapter = (src.build)(vec![folder], data_dir);
    let probe = probe_or_failure(adapter.as_ref());
    let mut files = adapter.discover()?;
    files.sort_by_key(|f| std::cmp::Reverse(f.mtime));
    let mut sample: Vec<_> = files.iter().take(SAMPLE_CANDIDATES).collect();
    sample.sort_by_key(|f| f.size);
    let recognized = (!files.is_empty()).then(|| {
        sample.iter().take(SAMPLE_PARSED).any(|f| {
            adapter.parse(f, 0).is_ok_and(|out| {
                out.events
                    .iter()
                    .any(|e| !matches!(e, IrEvent::Unknown { .. }))
            })
        })
    });
    Ok(FolderCheck {
        exists: true,
        sessions: files.len(),
        recognized,
        probe,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: &AgentId) -> FolderSettings {
        FolderSettings::default()
    }

    #[test]
    fn every_source_is_registered_and_builds() {
        let all = all_sources(&none);
        assert_eq!(all.len(), SOURCES.len());
        assert!(all.iter().all(|s| !s.roots.is_empty()));
        assert!(all.iter().all(|s| s.agent.registration().is_some()));
        let built = build_adapters(Path::new("/nonexistent"), &none, |_| true);
        assert_eq!(built.len(), all.len());
        assert!(built.iter().zip(&all).all(|(a, s)| a.agent() == s.agent));
        assert!(build_adapters(Path::new("/nonexistent"), &none, |_| false).is_empty());
        assert!(!is_supported(&AgentId::parse("x-mytool").unwrap()));
    }

    fn paths(roots: &[SourceRoot]) -> Vec<(&str, RootOrigin)> {
        roots
            .iter()
            .map(|r| (r.path.to_str().unwrap(), r.origin))
            .collect()
    }

    #[test]
    fn roots_follow_env_then_config_then_defaults() {
        use RootOrigin::*;
        let home = Path::new("/home/u");
        let defaults = || vec![PathBuf::from("/home/u/.a"), PathBuf::from("/home/u/.b")];
        let folders = |roots: &[&str], include_default| FolderSettings {
            roots: roots.iter().map(PathBuf::from).collect(),
            include_default,
        };

        // Nothing configured: the defaults.
        let r = resolve_roots(None, &FolderSettings::default(), defaults(), home);
        assert_eq!(
            paths(&r),
            [("/home/u/.a", Default), ("/home/u/.b", Default)]
        );

        // Added folders come after the defaults; `~/` is expanded; repeats are read once.
        let added = folders(&["/sync/a", "~/moved", "/home/u/.b", "/sync/a"], true);
        let r = resolve_roots(None, &added, defaults(), home);
        assert_eq!(
            paths(&r),
            [
                ("/home/u/.a", Default),
                ("/home/u/.b", Default),
                ("/sync/a", Config),
                ("/home/u/moved", Config),
            ]
        );

        // Without the defaults, only the configured folders; none configured means nothing.
        let r = resolve_roots(None, &folders(&["/sync/a"], false), defaults(), home);
        assert_eq!(paths(&r), [("/sync/a", Config)]);
        assert!(resolve_roots(None, &folders(&[], false), defaults(), home).is_empty());

        // The environment variable wins over everything.
        let r = resolve_roots(Some("/tmp/x".into()), &added, defaults(), home);
        assert_eq!(paths(&r), [("/tmp/x", Env)]);
    }

    #[test]
    fn verdicts_warn_about_folders_that_are_not_sessions() {
        let check = |exists, sessions, recognized, compatibility| FolderCheck {
            exists,
            sessions,
            recognized,
            probe: SourceProbe {
                compatibility,
                ..Default::default()
            },
        };
        use Compatibility::*;
        use FolderVerdict as V;
        assert_eq!(check(false, 0, None, Unchecked).verdict(), V::Missing);
        assert_eq!(check(true, 0, None, Unchecked).verdict(), V::NoSessions);
        assert_eq!(
            check(true, 4, Some(false), Unchecked).verdict(),
            V::Unrecognized
        );
        assert_eq!(check(true, 0, None, Unsupported).verdict(), V::Unsupported);
        assert_eq!(check(true, 4, Some(true), Partial).verdict(), V::Ok);
    }

    #[test]
    fn checking_a_folder_reads_it_with_that_agents_adapter() {
        let base = std::env::temp_dir().join(format!("aj-sources-check-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let project = base.join("sessions").join("-Users-u-p");
        std::fs::create_dir_all(&project).unwrap();
        // Not Claude Code records: found as a session file, but nothing reads as events.
        std::fs::write(project.join("x.jsonl"), b"{\"hello\":1}\n").unwrap();
        let data = base.join("data");

        let c = check_folder(&AgentId::CLAUDE, &base.join("sessions"), &data).unwrap();
        assert_eq!((c.sessions, c.recognized), (1, Some(false)));
        assert_eq!(c.verdict(), FolderVerdict::Unrecognized);

        // A real (synthetic) Claude Code session from the fixtures.
        let fixture =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/claude/basic.jsonl");
        let line = std::fs::read_to_string(fixture).unwrap();
        std::fs::write(project.join("x.jsonl"), line).unwrap();
        let c = check_folder(&AgentId::CLAUDE, &base.join("sessions"), &data).unwrap();
        assert_eq!(c.verdict(), FolderVerdict::Ok);

        // The same folder read as another agent's holds none of its sessions.
        let c = check_folder(&AgentId::DSH, &base.join("sessions"), &data).unwrap();
        assert_eq!(c.verdict(), FolderVerdict::NoSessions);
        let c = check_folder(&AgentId::CLAUDE, &base.join("missing"), &data).unwrap();
        assert_eq!(c.verdict(), FolderVerdict::Missing);
        std::fs::remove_dir_all(&base).ok();
    }
}
