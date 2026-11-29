//! Which folders an agent's sessions are read from: the environment variable, then the folders
//! the user configured, then the defaults, and the guard that keeps a configured folder away
//! from credentials and from Lantai's own data. Pure rules; the crate root supplies the paths.

use std::path::{Component, Path, PathBuf};

use aj_adapter::FolderSettings;

/// Where a listed folder comes from.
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

/// Why a configured folder may not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The folder contains an agent's default folder (the home folder, `~/.dsh` and the like).
    /// Such folders keep credentials and settings next to the sessions; carries the folder found.
    HoldsAgentFolder(PathBuf),
    /// The folder is inside Lantai's data folder or contains it (Lantai's own copies).
    LantaiData,
    /// The agent's sessions are already read from this folder.
    AlreadyRead,
}

impl Refusal {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::HoldsAgentFolder(_) => "holdsAgentFolder",
            Self::LantaiData => "lantaiData",
            Self::AlreadyRead => "alreadyRead",
        }
    }
}

/// Why a listed folder is not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Skip {
    /// The environment variable replaces every other folder.
    Overridden,
    /// A default folder the user chose not to read.
    Excluded,
    /// A configured folder the guard refuses (or one already read through another entry).
    Refused(Refusal),
}

impl Skip {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Overridden => "overridden",
            Self::Excluded => "excluded",
            Self::Refused(r) => r.as_str(),
        }
    }
}

/// One folder of an agent as the settings show it: read, or why not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedFolder {
    /// The folder as configured (a configured folder may start with `~/`).
    pub shown: PathBuf,
    /// The folder read: `~/` expanded, `.` and trailing separators removed.
    pub path: PathBuf,
    pub origin: RootOrigin,
    pub skip: Option<Skip>,
}

impl ListedFolder {
    pub fn is_read(&self) -> bool {
        self.skip.is_none()
    }
}

/// `~` or `~/…` relative to `home`, without `.` components or trailing separators.
pub fn normalize(path: &Path, home: &Path) -> PathBuf {
    let expanded = match path.strip_prefix("~") {
        Ok(rest) => home.join(rest),
        Err(_) => path.to_path_buf(),
    };
    expanded
        .components()
        .filter(|c| !matches!(c, Component::CurDir))
        .collect()
}

/// Decides whether a configured folder may be read. Paths are compared by `key` (the canonical
/// path where it exists), so a symlink or a different spelling of the same folder is caught.
pub struct Guard {
    key: fn(&Path) -> PathBuf,
    /// Every registered agent's default folders, keyed.
    protected: Vec<PathBuf>,
    /// Lantai's data folder, keyed.
    data_dir: PathBuf,
}

impl Guard {
    pub fn new(
        key: fn(&Path) -> PathBuf,
        protected: impl IntoIterator<Item = PathBuf>,
        data_dir: &Path,
    ) -> Self {
        Self {
            key,
            protected: protected.into_iter().map(|p| key(&p)).collect(),
            data_dir: key(data_dir),
        }
    }

    pub fn same(&self, a: &Path, b: &Path) -> bool {
        (self.key)(a) == (self.key)(b)
    }

    /// Why `folder` (normalized) may not be read, if it may not.
    pub fn refusal(&self, folder: &Path) -> Option<Refusal> {
        let k = (self.key)(folder);
        if let Some(p) = self
            .protected
            .iter()
            .find(|p| p.starts_with(&k) && **p != k)
        {
            return Some(Refusal::HoldsAgentFolder(p.clone()));
        }
        if k.starts_with(&self.data_dir) || self.data_dir.starts_with(&k) {
            return Some(Refusal::LantaiData);
        }
        None
    }
}

/// Every folder of one agent, in order: the environment override if set, the defaults, then the
/// configured folders. A folder is read unless the override replaces it, the user left the
/// defaults out, the guard refuses it, or an earlier entry already reads the same folder.
pub fn resolve(
    env: Option<PathBuf>,
    folders: &FolderSettings,
    defaults: Vec<PathBuf>,
    home: &Path,
    guard: &Guard,
) -> Vec<ListedFolder> {
    let overridden = env.is_some();
    let mut out: Vec<ListedFolder> = Vec::new();
    if let Some(path) = env {
        out.push(ListedFolder {
            shown: path.clone(),
            path,
            origin: RootOrigin::Env,
            skip: None,
        });
    }
    for path in defaults {
        let skip = if overridden {
            Some(Skip::Overridden)
        } else if !folders.include_default {
            Some(Skip::Excluded)
        } else {
            None
        };
        out.push(ListedFolder {
            shown: path.clone(),
            path,
            origin: RootOrigin::Default,
            skip,
        });
    }
    for shown in &folders.roots {
        let path = normalize(shown, home);
        let skip = if overridden {
            Some(Skip::Overridden)
        } else if let Some(r) = guard.refusal(&path) {
            Some(Skip::Refused(r))
        } else if out
            .iter()
            .any(|f| f.is_read() && guard.same(&f.path, &path))
        {
            Some(Skip::Refused(Refusal::AlreadyRead))
        } else {
            None
        };
        out.push(ListedFolder {
            shown: shown.clone(),
            path,
            origin: RootOrigin::Config,
            skip,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(p: &Path) -> PathBuf {
        p.to_path_buf()
    }

    fn guard() -> Guard {
        Guard::new(
            same,
            [
                PathBuf::from("/home/u/.a"),
                PathBuf::from("/home/u/.dsh/sessions"),
            ],
            Path::new("/home/u/Library/lantai"),
        )
    }

    fn listed(list: &[ListedFolder]) -> Vec<(&str, RootOrigin, Option<&'static str>)> {
        list.iter()
            .map(|f| {
                (
                    f.path.to_str().unwrap(),
                    f.origin,
                    f.skip.as_ref().map(Skip::as_str),
                )
            })
            .collect()
    }

    #[test]
    fn folders_follow_env_then_config_then_defaults() {
        use RootOrigin::*;
        let home = Path::new("/home/u");
        let defaults = || vec![PathBuf::from("/home/u/.a"), PathBuf::from("/home/u/.b")];
        let folders = |roots: &[&str], include_default| FolderSettings {
            roots: roots.iter().map(PathBuf::from).collect(),
            include_default,
        };
        let g = guard();

        let r = resolve(None, &FolderSettings::default(), defaults(), home, &g);
        assert_eq!(
            listed(&r),
            [("/home/u/.a", Default, None), ("/home/u/.b", Default, None)]
        );

        // Added folders come after the defaults; `~/` is expanded and the spelling normalized;
        // a folder already read is listed but not read again.
        let added = folders(&["/sync/a/", "~/moved", "/home/u/./.b", "/sync/a"], true);
        let r = resolve(None, &added, defaults(), home, &g);
        assert_eq!(
            listed(&r),
            [
                ("/home/u/.a", Default, None),
                ("/home/u/.b", Default, None),
                ("/sync/a", Config, None),
                ("/home/u/moved", Config, None),
                ("/home/u/.b", Config, Some("alreadyRead")),
                ("/sync/a", Config, Some("alreadyRead")),
            ]
        );
        assert_eq!(r[3].shown, Path::new("~/moved"));

        // Without the defaults they are listed but not read, and an added copy of one is read.
        let r = resolve(None, &folders(&["/home/u/.b"], false), defaults(), home, &g);
        assert_eq!(
            listed(&r),
            [
                ("/home/u/.a", Default, Some("excluded")),
                ("/home/u/.b", Default, Some("excluded")),
                ("/home/u/.b", Config, None),
            ]
        );

        // The environment variable replaces everything.
        let r = resolve(Some("/tmp/x".into()), &added, defaults(), home, &g);
        assert_eq!(r[0].path, Path::new("/tmp/x"));
        assert!(r[0].is_read());
        assert!(r[1..].iter().all(|f| f.skip == Some(Skip::Overridden)));
    }

    #[test]
    fn the_guard_keeps_folders_away_from_credentials_and_lantai_data() {
        let g = guard();
        let holds = |p: &str| Some(Refusal::HoldsAgentFolder(PathBuf::from(p)));
        // The home folder, the root and an agent's config folder hold default session folders.
        assert_eq!(g.refusal(Path::new("/home/u")), holds("/home/u/.a"));
        assert_eq!(g.refusal(Path::new("/")), holds("/home/u/.a"));
        assert_eq!(
            g.refusal(Path::new("/home/u/.dsh")),
            holds("/home/u/.dsh/sessions")
        );
        // A default folder itself, its subfolders and unrelated folders are fine.
        assert_eq!(g.refusal(Path::new("/home/u/.dsh/sessions")), None);
        assert_eq!(g.refusal(Path::new("/home/u/.a/sub")), None);
        assert_eq!(g.refusal(Path::new("/sync/claude")), None);
        // Lantai's data folder, anything inside it, and folders around it.
        let lantai = Some(Refusal::LantaiData);
        assert_eq!(g.refusal(Path::new("/home/u/Library/lantai")), lantai);
        assert_eq!(
            g.refusal(Path::new("/home/u/Library/lantai/cache/opencode")),
            lantai
        );
        assert_eq!(g.refusal(Path::new("/home/u/Library")), lantai);

        // Refused folders are listed with the reason and never read.
        let folders = FolderSettings {
            roots: vec![PathBuf::from("~"), PathBuf::from("~/.dsh")],
            include_default: true,
        };
        let r = resolve(None, &folders, Vec::new(), Path::new("/home/u"), &g);
        assert!(r.iter().all(|f| !f.is_read()));
        assert_eq!(
            r[1].skip,
            Some(Skip::Refused(holds("/home/u/.dsh/sessions").unwrap()))
        );
    }
}
