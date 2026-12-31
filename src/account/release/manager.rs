use std::{
    env, fmt,
    path::{Path, PathBuf},
};

/// The package manager that installed a binary, and alone replaces it.
#[derive(Clone, Copy)]
pub enum Manager {
    Homebrew,
    Mise,
    Nix,
}

impl Manager {
    /// `None` for a binary Postal may replace itself. `binary` must have its
    /// links resolved: a manager links to its files from elsewhere.
    pub fn of(binary: &Path) -> Option<Self> {
        store(binary).map(|(manager, _)| manager)
    }

    /// A path to `binary` that its next upgrade keeps, unlike the directory of
    /// a version. `None` where no such link leads to this very binary.
    pub fn link(binary: &Path) -> Option<PathBuf> {
        let (manager, store) = store(binary)?;
        let mut below = binary.strip_prefix(store).ok()?.components();
        let (tool, _version) = (below.next()?, below.next()?);
        let links = match manager {
            Self::Homebrew => vec![store.with_file_name("opt").join(tool).join(below)],
            Self::Mise => vec![store.join(tool).join("latest").join(below)],
            Self::Nix => on_path_outside(store),
        };

        links
            .into_iter()
            .find(|link| link.canonicalize().is_ok_and(|found| found == binary))
    }

    /// The commands that upgrade Postal, one for each way it may be installed.
    pub const fn upgrades(self) -> &'static [&'static str] {
        match self {
            Self::Homebrew => &["brew update && brew upgrade postal"],
            Self::Mise => &["mise upgrade github:kryptamine/postal"],
            Self::Nix => &["nix profile upgrade postal", "nix flake update postal"],
        }
    }
}

impl fmt::Display for Manager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Homebrew => "Homebrew",
            Self::Mise => "mise",
            Self::Nix => "Nix",
        })
    }
}

/// The directory a manager keeps its tools in, `binary` among them.
fn store(binary: &Path) -> Option<(Manager, &Path)> {
    let mut stores = binary.ancestors().skip(3);
    let cellar = stores.clone().find(|dir| dir.ends_with("Cellar"));
    if let Some(cellar) = cellar {
        return Some((Manager::Homebrew, cellar));
    }

    let nix = stores.clone().find(|dir| dir.ends_with("nix/store"));
    if let Some(nix) = nix {
        return Some((Manager::Nix, nix));
    }

    let known: Vec<_> = mise_installs()
        .filter_map(|dir| dir.canonicalize().ok())
        .collect();
    stores
        .find(|dir| known.iter().any(|known| known == dir) || installs_postal(dir, binary))
        .map(|installs| (Manager::Mise, installs))
}

/// Where `PATH` may hold a Nix profile's `postal`. `nix shell` puts the
/// store's own directory there, which garbage collection deletes.
fn on_path_outside(store: &Path) -> Vec<PathBuf> {
    env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .filter(|dir| dir.is_absolute() && !dir.starts_with(store))
        .map(|dir| dir.join("postal"))
        .collect()
}

/// Whether `dir` is an `installs/` and `binary` in it is of a tool named as
/// mise names Postal: `github-kryptamine-postal`. Started from outside a
/// shell, Postal may not see the variables that say where mise keeps it.
fn installs_postal(dir: &Path, binary: &Path) -> bool {
    let tool = binary
        .strip_prefix(dir)
        .ok()
        .and_then(|below| below.iter().next()?.to_str());
    dir.ends_with("installs") && tool.is_some_and(|tool| tool.ends_with("postal"))
}

/// Where mise keeps its tools, by its own variables and by default.
fn mise_installs() -> impl Iterator<Item = PathBuf> {
    [
        ("MISE_INSTALLS_DIR", ""),
        ("MISE_DATA_DIR", "installs"),
        ("XDG_DATA_HOME", "mise/installs"),
        ("HOME", ".local/share/mise/installs"),
    ]
    .into_iter()
    .filter_map(|(variable, below)| Some(PathBuf::from(env::var_os(variable)?).join(below)))
    .filter(|dir| dir.is_absolute())
}
