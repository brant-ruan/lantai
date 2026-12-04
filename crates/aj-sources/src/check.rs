//! Whether a folder holds an agent's sessions: read with that agent's adapter alone (nothing is
//! stored), for the warning next to an added folder and for the check before adding one.

use std::path::{Path, PathBuf};

use aj_adapter::{CompatReason, Compatibility, FolderSettings, SourceProbe};
use aj_ir::{AgentId, IrEvent};
use anyhow::{Context, Result};

use crate::folders::{normalize, Refusal};
use crate::{guard, home, info, probe_or_failure, source};

/// What one folder holds, read with one agent's adapter alone.
#[derive(Debug, Clone, Default)]
pub struct FolderCheck {
    pub exists: bool,
    /// Sessions the adapter finds in the folder.
    pub sessions: usize,
    /// Whether a sample of those sessions parses into events other than unknown records;
    /// `None` without sessions. `Some(false)` also when the folder could not be read at all.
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

    /// Whether adding a folder with this verdict needs the user to confirm: its files are not
    /// this agent's sessions, or not in a version Lantai reads. A missing or empty folder may
    /// fill later, so it is added as is.
    pub fn needs_confirmation(self) -> bool {
        matches!(self, Self::Unrecognized | Self::Unsupported)
    }
}

impl FolderCheck {
    pub fn verdict(&self) -> FolderVerdict {
        if !self.exists {
            FolderVerdict::Missing
        } else if self.probe.compatibility == Compatibility::Unsupported {
            FolderVerdict::Unsupported
        } else if self.recognized == Some(false) {
            FolderVerdict::Unrecognized
        } else if self.sessions == 0 {
            FolderVerdict::NoSessions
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
/// The caller makes sure the guard allows the folder.
pub fn check_folder(agent: &AgentId, folder: &Path, data_dir: &Path) -> Result<FolderCheck> {
    let src = source(agent)
        .with_context(|| format!("Lantai cannot read {} yet", agent.product_name()))?;
    let folder = normalize(folder, &home());
    if !folder.is_dir() {
        return Ok(FolderCheck::default());
    }
    let adapter = (src.build)(vec![folder], data_dir);
    let probe = probe_or_failure(adapter.as_ref());
    let mut files = match adapter.discover() {
        Ok(files) => files,
        // Unreadable (macOS refuses access, a database that cannot be copied): the folder does
        // not read as this agent's sessions, and the probe says why.
        Err(e) => {
            return Ok(FolderCheck {
                exists: true,
                sessions: 0,
                recognized: Some(false),
                probe: SourceProbe {
                    reason: Some(CompatReason::ProbeFailed(format!("{e:#}"))),
                    ..probe
                },
            })
        }
    };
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

/// What adding a folder would do, checked before it is saved.
#[derive(Debug, Clone)]
pub struct FolderVet {
    /// The folder as it would be read (`~/` expanded, normalized).
    pub path: PathBuf,
    /// Why it may not be added; it is then not read at all, so `check` is `None`.
    pub refusal: Option<Refusal>,
    pub check: Option<FolderCheck>,
    /// A subfolder named like the agent's default folder (`projects`, `sessions`) that does hold
    /// its sessions, when the folder itself does not: the folder the user probably meant.
    pub suggestion: Option<(PathBuf, usize)>,
}

/// Check `folder` before adding it to `agent`'s folders (currently `folders`).
pub fn vet_folder(
    agent: &AgentId,
    folder: &Path,
    folders: &FolderSettings,
    data_dir: &Path,
) -> Result<FolderVet> {
    let src = source(agent)
        .with_context(|| format!("Lantai cannot read {} yet", agent.product_name()))?;
    let home = home();
    let path = normalize(folder, &home);
    let guard = guard(data_dir, &home);
    let read = info(src, folders, data_dir).folders;
    let already = |p: &Path| read.iter().any(|f| f.is_read() && guard.same(&f.path, p));
    let refusal = guard
        .refusal(&path)
        .or_else(|| already(&path).then_some(Refusal::AlreadyRead));
    if refusal.is_some() {
        return Ok(FolderVet {
            path,
            refusal,
            check: None,
            suggestion: None,
        });
    }
    let check = check_folder(agent, &path, data_dir)?;
    let suggestion = if matches!(
        check.verdict(),
        FolderVerdict::NoSessions | FolderVerdict::Unrecognized
    ) {
        let mut leaves: Vec<_> = (src.default_roots)(&home)
            .iter()
            .filter_map(|d| d.file_name().map(PathBuf::from))
            .collect();
        leaves.dedup();
        leaves.iter().map(|leaf| path.join(leaf)).find_map(|sub| {
            // The subfolder can be a link elsewhere, so it is guarded like the folder itself.
            if already(&sub) || guard.refusal(&sub).is_some() {
                return None;
            }
            let c = check_folder(agent, &sub, data_dir).ok()?;
            (c.verdict() == FolderVerdict::Ok).then_some((sub, c.sessions))
        })
    } else {
        None
    };
    Ok(FolderVet {
        path,
        refusal: None,
        check: Some(check),
        suggestion,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(V::Unrecognized.needs_confirmation() && V::Unsupported.needs_confirmation());
        assert!(![V::Ok, V::Missing, V::NoSessions]
            .iter()
            .any(|v| v.needs_confirmation()));
    }

    fn temp(name: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("aj-sources-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    fn fixture() -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/claude/basic.jsonl");
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn checking_a_folder_reads_it_with_that_agents_adapter() {
        let base = temp("check");
        let project = base.join("sessions").join("-Users-u-p");
        std::fs::create_dir_all(&project).unwrap();
        // Not Claude Code records: found as a session file, but nothing reads as events.
        std::fs::write(project.join("x.jsonl"), b"{\"hello\":1}\n").unwrap();
        let data = base.join("data");

        let c = check_folder(&AgentId::CLAUDE, &base.join("sessions"), &data).unwrap();
        assert_eq!((c.sessions, c.recognized), (1, Some(false)));
        assert_eq!(c.verdict(), FolderVerdict::Unrecognized);

        // A real (synthetic) Claude Code session from the fixtures.
        std::fs::write(project.join("x.jsonl"), fixture()).unwrap();
        let c = check_folder(&AgentId::CLAUDE, &base.join("sessions"), &data).unwrap();
        assert_eq!(c.verdict(), FolderVerdict::Ok);

        // The same folder read as another agent's holds none of its sessions.
        let c = check_folder(&AgentId::DSH, &base.join("sessions"), &data).unwrap();
        assert_eq!(c.verdict(), FolderVerdict::NoSessions);
        let c = check_folder(&AgentId::CLAUDE, &base.join("missing"), &data).unwrap();
        assert_eq!(c.verdict(), FolderVerdict::Missing);

        // A folder the adapter cannot read at all asks for confirmation and says why.
        let broken = base.join("opencode");
        std::fs::create_dir_all(&broken).unwrap();
        std::fs::write(broken.join("opencode.db"), "not a database").unwrap();
        let c = check_folder(&AgentId::OPENCODE, &broken, &data).unwrap();
        assert_eq!(c.verdict(), FolderVerdict::Unrecognized);
        assert!(matches!(c.probe.reason, Some(CompatReason::ProbeFailed(_))));
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn vetting_refuses_lantai_data_and_suggests_the_sessions_subfolder() {
        let base = temp("vet");
        // A moved Claude Code config folder: its sessions are in `projects/`.
        let config = base.join("claude-config");
        let project = config.join("projects").join("-Users-u-p");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join("s.jsonl"), fixture()).unwrap();
        let data = base.join("data");
        let none = FolderSettings::default();

        let v = vet_folder(&AgentId::CLAUDE, &config, &none, &data).unwrap();
        assert_eq!(v.refusal, None);
        assert_eq!(v.check.unwrap().verdict(), FolderVerdict::NoSessions);
        assert_eq!(v.suggestion, Some((config.join("projects"), 1)));

        // The folder itself is fine and needs no suggestion.
        let v = vet_folder(&AgentId::CLAUDE, &config.join("projects"), &none, &data).unwrap();
        assert_eq!(v.check.unwrap().verdict(), FolderVerdict::Ok);
        assert_eq!(v.suggestion, None);

        // Once added it is already read; Lantai's data folder is never a session folder.
        let added = FolderSettings {
            roots: vec![config.join("projects")],
            include_default: true,
        };
        let v = vet_folder(&AgentId::CLAUDE, &config.join("projects/"), &added, &data).unwrap();
        assert_eq!(v.refusal, Some(Refusal::AlreadyRead));
        assert!(v.check.is_none());
        let v = vet_folder(&AgentId::CLAUDE, &config, &added, &data).unwrap();
        assert_eq!(v.suggestion, None, "the suggested folder is already read");
        std::fs::create_dir_all(data.join("cache")).unwrap();
        let v = vet_folder(&AgentId::CLAUDE, &data.join("cache"), &none, &data).unwrap();
        assert_eq!(v.refusal, Some(Refusal::LantaiData));

        // The home folder holds every agent's default folders.
        let v = vet_folder(&AgentId::CLAUDE, Path::new("~"), &none, &data).unwrap();
        assert!(matches!(v.refusal, Some(Refusal::HoldsAgentFolder(_))));
        std::fs::remove_dir_all(&base).ok();
    }
}
