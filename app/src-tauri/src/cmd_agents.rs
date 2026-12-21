//! Agent source commands: which coding agents are known, which folders their sessions are read
//! from (defaults, folders the user added, an environment override) and what each added folder
//! holds, and the per-agent enable / pre-digest switches and folders stored in `config.toml`.

use std::path::{Path, PathBuf};

use aj_adapter::{CompatReason, Compatibility, SourceProbe};
use aj_ir::AgentId;
use aj_report::AppConfig;
use aj_sources::{FolderCheck, ListedFolder, Refusal, RootOrigin, Skip, SourceInfo};
use anyhow::bail;
use serde::Serialize;

use crate::error::CmdResult;
use crate::pickers;
use crate::state::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceRootDto {
    pub path: String,
    pub exists: bool,
    /// `env` | `config` | `default`.
    pub origin: &'static str,
    /// Whether sessions are read from it: defaults can be excluded, and an environment variable
    /// replaces every other folder.
    pub read: bool,
    /// Why it is not read: `overridden` | `excluded` | `alreadyRead` | `lantaiData` |
    /// `holdsAgentFolder`.
    pub skip: Option<&'static str>,
    /// For `holdsAgentFolder`: the agent folder it contains.
    pub holds: Option<String>,
    /// What an added folder holds, read with this agent's adapter.
    pub check: Option<FolderCheckDto>,
}

/// What adding a folder would do: refused (`alreadyRead` | `lantaiData` | `holdsAgentFolder`),
/// or what it holds and, when it holds no sessions, a subfolder that does.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderVetDto {
    pub path: String,
    pub refusal: Option<&'static str>,
    pub holds: Option<String>,
    pub check: Option<FolderCheckDto>,
    /// Whether adding it needs the user's confirmation.
    pub needs_confirmation: bool,
    pub suggestion: Option<String>,
    pub suggestion_sessions: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredHostFolderDto {
    pub host: String,
    pub agent: String,
    pub agent_name: String,
    pub path: String,
    pub already_added: bool,
    pub agent_enabled: bool,
    pub check: FolderCheckDto,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderCheckDto {
    /// `ok` | `missing` | `noSessions` | `unrecognized` | `unsupported`.
    pub verdict: &'static str,
    pub sessions: usize,
    pub versions: Vec<String>,
    pub compat_reason: Option<CompatReasonDto>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSwitchDto {
    pub agent: String,
    pub name: String,
    pub enabled: bool,
    pub pre_digest: bool,
}

fn switches(cfg: &AppConfig, agent: &AgentId) -> AgentSwitchDto {
    let settings = cfg.agent(agent);
    AgentSwitchDto {
        agent: agent.as_str().to_string(),
        name: agent.product_name().to_string(),
        enabled: settings.enabled,
        pre_digest: settings.enabled && settings.pre_digest,
    }
}

#[tauri::command(async)]
pub fn agent_switches(state: tauri::State<'_, AppState>) -> CmdResult<Vec<AgentSwitchDto>> {
    let cfg = state.load_config()?;
    Ok(roster(&cfg))
}

fn roster(cfg: &AppConfig) -> Vec<AgentSwitchDto> {
    aj_sources::supported_agents()
        .map(|id| switches(cfg, &id))
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSourceDto {
    #[serde(flatten)]
    pub switches: AgentSwitchDto,
    /// Every folder, read or not: the override first if set, then defaults, then added ones.
    pub roots: Vec<SourceRootDto>,
    /// Whether the default folders are read as well as added ones.
    pub include_default: bool,
    /// The environment variable that overrides the folders, when it is set.
    pub env_override: Option<String>,
    pub detected: bool,
    /// `unchecked` | `supported` | `partial` | `unsupported`: whether the local data's format
    /// (agent version) is one the adapter reads.
    pub compatibility: &'static str,
    /// Agent versions seen in the local data.
    pub versions: Vec<String>,
    pub compat_reason: Option<CompatReasonDto>,
    /// Sessions already in the database. They stay visible when the agent is disabled; a
    /// disabled agent just stops being scanned, so they are no longer updated.
    pub stored_sessions: u64,
}

/// Why the local data is not fully read; the frontend words it in the interface language.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CompatReasonDto {
    NewerFormat,
    SessionsInNewerFormat { count: u64 },
    UntestedVersions { versions: Vec<String> },
    UnrecognizedLayout,
    ProbeFailed { message: String },
}

impl From<CompatReason> for CompatReasonDto {
    fn from(r: CompatReason) -> Self {
        match r {
            CompatReason::NewerFormat => Self::NewerFormat,
            CompatReason::SessionsInNewerFormat(count) => Self::SessionsInNewerFormat { count },
            CompatReason::UntestedVersions(versions) => Self::UntestedVersions { versions },
            CompatReason::UnrecognizedLayout => Self::UnrecognizedLayout,
            CompatReason::ProbeFailed(message) => Self::ProbeFailed { message },
        }
    }
}

fn compatibility_str(c: Compatibility) -> &'static str {
    match c {
        Compatibility::Unchecked => "unchecked",
        Compatibility::Supported => "supported",
        Compatibility::Partial => "partial",
        Compatibility::Unsupported => "unsupported",
    }
}

fn check_dto(check: Result<FolderCheck, anyhow::Error>) -> FolderCheckDto {
    match check {
        Ok(c) => FolderCheckDto {
            verdict: c.verdict().as_str(),
            sessions: c.sessions,
            versions: c.probe.versions,
            compat_reason: c.probe.reason.map(Into::into),
        },
        Err(e) => FolderCheckDto {
            verdict: "unrecognized",
            sessions: 0,
            versions: Vec::new(),
            compat_reason: Some(CompatReasonDto::ProbeFailed {
                message: format!("{e:#}"),
            }),
        },
    }
}

fn holds(r: Option<&Refusal>) -> Option<String> {
    match r {
        Some(Refusal::HoldsAgentFolder(p)) => Some(p.to_string_lossy().into_owned()),
        _ => None,
    }
}

/// The folders shown for one agent. Added folders that are read are checked.
fn roots_dto(src: &SourceInfo, data_dir: &Path) -> Vec<SourceRootDto> {
    src.folders
        .iter()
        .map(|f: &ListedFolder| {
            let check = (f.origin == RootOrigin::Config && f.is_read())
                .then(|| check_dto(aj_sources::check_folder(&src.agent, &f.path, data_dir)));
            let refusal = match &f.skip {
                Some(Skip::Refused(r)) => Some(r),
                _ => None,
            };
            SourceRootDto {
                path: f.shown.to_string_lossy().into_owned(),
                exists: f.path.is_dir(),
                origin: f.origin.as_str(),
                read: f.is_read(),
                skip: f.skip.as_ref().map(Skip::as_str),
                holds: holds(refusal),
                check,
            }
        })
        .collect()
}

fn sources_dto(state: &AppState, cfg: &AppConfig) -> CmdResult<Vec<AgentSourceDto>> {
    let folders = cfg.folders();
    let probes = aj_sources::probe_all(&state.data_dir, &folders);
    let stored = state
        .open_store()
        .and_then(|s| s.session_counts_by_agent())?;
    Ok(aj_sources::all_sources(&state.data_dir, &folders)
        .into_iter()
        .map(|src| {
            let settings = cfg.agent(&src.agent);
            let probe = probes
                .iter()
                .find(|(k, _)| *k == src.agent)
                .map(|(_, p)| p.clone())
                .unwrap_or_else(SourceProbe::default);
            AgentSourceDto {
                switches: switches(cfg, &src.agent),
                detected: src.detected(),
                roots: roots_dto(&src, &state.data_dir),
                include_default: settings.include_default,
                env_override: src.env_override().then(|| src.env_var.to_string()),

                compatibility: compatibility_str(probe.compatibility),
                versions: probe.versions,
                compat_reason: probe.reason.map(Into::into),
                stored_sessions: stored
                    .iter()
                    .find(|(k, _)| *k == src.agent)
                    .map_or(0, |(_, n)| *n),
            }
        })
        .collect())
}

fn supported(agent: &str) -> anyhow::Result<AgentId> {
    let kind = AgentId::parse(agent)?;
    if !aj_sources::is_supported(&kind) {
        bail!("Lantai cannot read {} yet", kind.product_name());
    }
    Ok(kind)
}

// Probing reads (and for OpenCode copies) local data, so these run off the main thread.
#[tauri::command(async)]
pub fn agent_sources(state: tauri::State<'_, AppState>) -> CmdResult<Vec<AgentSourceDto>> {
    let cfg = state.load_config()?;
    sources_dto(&state, &cfg)
}

#[tauri::command(async)]
pub fn set_agent_settings(
    state: tauri::State<'_, AppState>,
    agent: String,
    enabled: bool,
    pre_digest: bool,
) -> CmdResult<Vec<AgentSwitchDto>> {
    let cfg = state.modify_config(|cfg| {
        cfg.set_agent_enabled(&supported(&agent)?, enabled, pre_digest);
        Ok(())
    })?;
    Ok(roster(&cfg))
}

/// Save an agent's added folders and whether its defaults are read too. The listing returned
/// checks each added folder; the front end rescans afterwards.
#[tauri::command(async)]
pub fn set_agent_folders(
    state: tauri::State<'_, AppState>,
    agent: String,
    roots: Vec<String>,
    include_default: bool,
) -> CmdResult<Vec<AgentSourceDto>> {
    let cfg = state.modify_config(|cfg| {
        let roots = roots.iter().map(|r| PathBuf::from(r.trim())).collect();
        cfg.set_agent_roots(&supported(&agent)?, roots, include_default)
    })?;
    sources_dto(&state, &cfg)
}

/// Check a folder before adding it to an agent's folders: whether it may be added, what it holds,
/// and a subfolder with the agent's sessions when it holds none. Nothing is saved.
#[tauri::command(async)]
pub fn check_agent_folder(
    state: tauri::State<'_, AppState>,
    agent: String,
    path: String,
) -> CmdResult<FolderVetDto> {
    let cfg = state.load_config()?;
    let kind = supported(&agent)?;
    let vet = aj_sources::vet_folder(
        &kind,
        &PathBuf::from(path.trim()),
        &cfg.agent(&kind).folders(),
        &state.data_dir,
    )?;
    let needs_confirmation = vet
        .check
        .as_ref()
        .is_some_and(|c| c.verdict().needs_confirmation());
    Ok(FolderVetDto {
        path: vet.path.to_string_lossy().into_owned(),
        refusal: vet.refusal.as_ref().map(Refusal::as_str),
        holds: holds(vet.refusal.as_ref()),
        check: vet.check.map(|c| check_dto(Ok(c))),
        needs_confirmation,
        suggestion_sessions: vet.suggestion.as_ref().map_or(0, |(_, n)| *n),
        suggestion: vet
            .suggestion
            .map(|(p, _)| p.to_string_lossy().into_owned()),
    })
}

/// Look for known third-party app folders holding a supported agent's sessions.
#[tauri::command(async)]
pub fn find_host_folders(
    state: tauri::State<'_, AppState>,
) -> CmdResult<Vec<DiscoveredHostFolderDto>> {
    let cfg = state.load_config()?;
    let folders = cfg.folders();
    Ok(aj_sources::discover_host_folders(&state.data_dir, &folders)
        .into_iter()
        .map(|d| DiscoveredHostFolderDto {
            host: d.host,
            agent: d.agent.as_str().to_string(),
            agent_name: d.agent.product_name().to_string(),
            path: d.shown.to_string_lossy().into_owned(),
            already_added: d.already_read,
            agent_enabled: cfg.agent(&d.agent).enabled,
            check: check_dto(Ok(d.check)),
        })
        .collect())
}

/// Ask for a session folder to add; `None` when the user cancels.
#[tauri::command]
pub async fn choose_agent_folder(
    prompt: String,
    start: Option<String>,
) -> CmdResult<Option<String>> {
    let start = start.and_then(|s| pickers::existing_dir(&PathBuf::from(s)));
    Ok(pickers::choose_folder(prompt, start)
        .await?
        .map(|p| p.to_string_lossy().into_owned()))
}
