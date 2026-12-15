//! Known third-party host apps and agent IDEs that store a supported agent's sessions in an
//! isolated folder outside the agent's default location.
//!
//! Entries live in `known_hosts.toml`, are checked only when requested (Settings -> Agents and
//! `aj doctor`), and feed [`crate::guard`] so parent application folders holding credentials
//! cannot be added as session roots.

use std::path::{Path, PathBuf};

use aj_adapter::{CompatReason, FolderSettings, SourceProbe};
use aj_ir::AgentId;
use anyhow::{bail, Context, Result};
use serde::Deserialize;

use crate::folders::{normalize, RootOrigin, Skip};
use crate::{check_folder, home, info_with_home, source, FolderCheck};

const KNOWN_HOSTS_TOML: &str = include_str!("../known_hosts.toml");

/// One built-in entry mapping a third-party host app to an agent's isolated session root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownHost {
    pub host: String,
    pub agent: AgentId,
    pub path: PathBuf,
    pub os: Option<String>,
}

/// An existing third-party host session folder found on this machine, with its adapter check.
#[derive(Debug, Clone)]
pub struct DiscoveredHostFolder {
    pub host: String,
    pub agent: AgentId,
    /// Path as configured in the catalog (typically `~/...` for display and `config.toml`).
    pub shown: PathBuf,
    /// Normalized path on disk.
    pub path: PathBuf,
    pub already_read: bool,
    pub check: FolderCheck,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawKnownHosts {
    #[serde(default)]
    host: Vec<RawHost>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawHost {
    host: String,
    agent: String,
    path: String,
    os: Option<String>,
}

/// Parse the declarative host catalog TOML into typed entries.
pub fn parse_known_hosts(raw: &str) -> Result<Vec<KnownHost>> {
    let parsed: RawKnownHosts = toml::from_str(raw).context("invalid known_hosts.toml")?;
    let mut out = Vec::with_capacity(parsed.host.len());
    for entry in parsed.host {
        let host = entry.host.trim();
        if host.is_empty() {
            bail!("known_hosts entry has an empty host name");
        }
        let path = entry.path.trim();
        if path.is_empty() {
            bail!("known_hosts entry for {host:?} has an empty path");
        }
        let agent = AgentId::parse(entry.agent.trim())
            .with_context(|| format!("invalid agent id in known_hosts entry for {host:?}"))?;
        let os = match entry.os {
            Some(o) => {
                let trimmed = o.trim();
                if trimmed.is_empty() {
                    bail!("known_hosts entry for {host:?} has an empty os");
                }
                Some(trimmed.to_string())
            }
            None => None,
        };
        out.push(KnownHost {
            host: host.to_string(),
            agent,
            path: PathBuf::from(path),
            os,
        });
    }
    Ok(out)
}

/// Built-in entries applicable to `os` (compared against `std::env::consts::OS`).
pub fn known_hosts_for_os(os: &str) -> Vec<KnownHost> {
    parse_known_hosts(KNOWN_HOSTS_TOML)
        .expect("built-in known_hosts.toml must be valid")
        .into_iter()
        .filter(|h| h.os.as_deref().is_none_or(|target| target == os))
        .collect()
}

/// Built-in entries applicable to the current operating system.
pub fn current_known_hosts() -> Vec<KnownHost> {
    known_hosts_for_os(std::env::consts::OS)
}

/// Normalized host session paths for the current OS, added to [`crate::guard`]'s protected set.
pub fn protected_paths(home: &Path) -> Vec<PathBuf> {
    current_known_hosts()
        .into_iter()
        .map(|h| normalize(&h.path, home))
        .collect()
}

/// Inspect existing known third-party host folders on this machine using each agent's adapter.
pub fn discover_host_folders(
    data_dir: &Path,
    folders: &dyn Fn(&AgentId) -> FolderSettings,
) -> Vec<DiscoveredHostFolder> {
    discover_host_folders_with(&current_known_hosts(), &home(), data_dir, folders)
}

pub(crate) fn discover_host_folders_with(
    hosts: &[KnownHost],
    home: &Path,
    data_dir: &Path,
    folders: &dyn Fn(&AgentId) -> FolderSettings,
) -> Vec<DiscoveredHostFolder> {
    let guard = crate::guard(data_dir, home);
    let mut out = Vec::new();
    for entry in hosts {
        let Some(src) = source(&entry.agent) else {
            continue;
        };
        let path = normalize(&entry.path, home);
        if !path.is_dir() {
            continue;
        }
        let listed = info_with_home(src, &folders(&entry.agent), data_dir, home).folders;
        let already_read = listed.iter().any(|f| {
            (f.is_read() || (f.origin == RootOrigin::Config && f.skip == Some(Skip::Overridden)))
                && guard.same(&f.path, &path)
        });
        let check = match check_folder(&entry.agent, &path, data_dir) {
            Ok(c) => c,
            Err(e) => FolderCheck {
                exists: true,
                sessions: 0,
                recognized: Some(false),
                probe: SourceProbe {
                    reason: Some(CompatReason::ProbeFailed(format!("{e:#}"))),
                    ..Default::default()
                },
            },
        };
        out.push(DiscoveredHostFolder {
            host: entry.host.clone(),
            agent: entry.agent.clone(),
            shown: entry.path.clone(),
            path,
            already_read,
            check,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{is_supported, vet_folder, FolderVerdict, Refusal};

    fn temp(name: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("aj-hosts-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    #[test]
    fn builtin_catalog_is_valid_and_filters_by_os() {
        let all = parse_known_hosts(KNOWN_HOSTS_TOML).unwrap();
        assert!(!all.is_empty());
        assert!(all.iter().all(|h| is_supported(&h.agent)));

        let mac = known_hosts_for_os("macos");
        assert!(mac
            .iter()
            .any(|h| h.host == "Orca" && h.agent == AgentId::ANTIGRAVITY));

        let linux = known_hosts_for_os("linux");
        assert!(!linux.iter().any(|h| h.host == "Orca"));
    }

    #[test]
    fn discovers_existing_host_folders_and_marks_already_read() {
        let base = temp("discover");
        let home_dir = base.join("home");
        let data = base.join("data");
        let orca_sessions = home_dir.join("Library/Application Support/orca/agy-sessions");
        let logs = orca_sessions.join("sess-1/brain/conv-1/.system_generated/logs");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(
            logs.join("transcript_full.jsonl"),
            concat!(
                r#"{"step_index":0,"source":"USER_EXPLICIT","type":"USER_INPUT","status":"DONE","created_at":"2026-12-15T01:00:00Z","content":"<USER_REQUEST>\nhello\n</USER_REQUEST>"}"#,
                "\n"
            ),
        )
        .unwrap();

        let hosts = vec![
            KnownHost {
                host: "Orca".into(),
                agent: AgentId::ANTIGRAVITY,
                path: PathBuf::from("~/Library/Application Support/orca/agy-sessions"),
                os: Some("macos".into()),
            },
            KnownHost {
                host: "MissingApp".into(),
                agent: AgentId::ANTIGRAVITY,
                path: PathBuf::from("~/Library/Application Support/missing/sessions"),
                os: None,
            },
        ];

        let none = |_: &AgentId| FolderSettings::default();
        let found = discover_host_folders_with(&hosts, &home_dir, &data, &none);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].host, "Orca");
        assert_eq!(found[0].agent, AgentId::ANTIGRAVITY);
        assert_eq!(
            found[0].shown,
            PathBuf::from("~/Library/Application Support/orca/agy-sessions")
        );
        assert_eq!(found[0].path, orca_sessions);
        assert!(!found[0].already_read);
        assert_eq!(found[0].check.verdict(), FolderVerdict::Ok);
        assert_eq!(found[0].check.sessions, 1);

        // Configured with `~/` matches.
        let with_tilde = |a: &AgentId| {
            if *a == AgentId::ANTIGRAVITY {
                FolderSettings {
                    roots: vec![PathBuf::from(
                        "~/Library/Application Support/orca/agy-sessions",
                    )],
                    include_default: true,
                }
            } else {
                FolderSettings::default()
            }
        };
        let found = discover_host_folders_with(&hosts, &home_dir, &data, &with_tilde);
        assert!(found[0].already_read);

        // Configured with expanded path also matches.
        let with_abs = |a: &AgentId| {
            if *a == AgentId::ANTIGRAVITY {
                FolderSettings {
                    roots: vec![orca_sessions.clone()],
                    include_default: true,
                }
            } else {
                FolderSettings::default()
            }
        };
        let found = discover_host_folders_with(&hosts, &home_dir, &data, &with_abs);
        assert!(found[0].already_read);

        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn guard_protects_known_host_parent_folders_on_current_os() {
        let base = temp("guard");
        let home_dir = base.join("home");
        let data = base.join("data");
        let guard = crate::guard(&data, &home_dir);
        for host in current_known_hosts() {
            let full = normalize(&host.path, &home_dir);
            assert_eq!(guard.refusal(&full), None);
            if let Some(parent) = full.parent() {
                assert_eq!(
                    guard.refusal(parent),
                    Some(Refusal::HoldsAgentFolder(full.clone()))
                );
            }
        }
        // Also ensure vet_folder on real home rejects the Orca root when on macOS.
        if cfg!(target_os = "macos") {
            let vet = vet_folder(
                &AgentId::ANTIGRAVITY,
                Path::new("~/Library/Application Support/orca"),
                &FolderSettings::default(),
                &data,
            )
            .unwrap();
            assert!(matches!(vet.refusal, Some(Refusal::HoldsAgentFolder(_))));
        }
        std::fs::remove_dir_all(&base).ok();
    }
}
