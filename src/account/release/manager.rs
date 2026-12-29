use std::{
    env, fmt,
    path::{Path, PathBuf},
};

/// The package manager that installed a binary, and alone replaces it.
#[derive(Clone, Copy)]
pub enum Manager {
    Homebrew,
    Mise,
}

impl Manager {
    /// `None` for a binary Postal may replace itself. `binary` must have its
    /// links resolved: a manager links to its files from elsewhere.
    pub fn of(binary: &Path) -> Option<Self> {
        if in_cellar(binary) {
            return Some(Self::Homebrew);
        }

        let known = mise_installs()
            .filter_map(|dir| dir.canonicalize().ok())
            .any(|dir| binary.starts_with(dir));
        (known || in_installs(binary)).then_some(Self::Mise)
    }

    /// A path to `binary` that its next upgrade keeps, unlike the directory of
    /// a version. `None` where no such link leads to this very binary.
    pub fn link(self, binary: &Path) -> Option<PathBuf> {
        let leads_here = |link: &PathBuf| link.canonicalize().is_ok_and(|target| target == binary);
        match self {
            Self::Homebrew => binary
                .ancestors()
                .find(|dir| dir.file_name().is_some_and(|name| name == "Cellar"))
                .map(|cellar| cellar.with_file_name("bin").join("postal"))
                .filter(leads_here),
            Self::Mise => binary
                .ancestors()
                .skip(1)
                .filter_map(|version| {
                    let inside = binary.strip_prefix(version).ok()?;
                    Some(version.with_file_name("latest").join(inside))
                })
                .find(leads_here),
        }
    }

    pub const fn upgrade(self) -> &'static str {
        match self {
            Self::Homebrew => "brew update && brew upgrade postal",
            Self::Mise => "mise upgrade github:kryptamine/postal",
        }
    }
}

impl fmt::Display for Manager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Homebrew => "Homebrew",
            Self::Mise => "mise",
        })
    }
}

/// Whether `binary` is somewhere under `Cellar/<formula>/<version>/`.
fn in_cellar(binary: &Path) -> bool {
    binary
        .ancestors()
        .skip(3)
        .any(|dir| dir.file_name().is_some_and(|name| name == "Cellar"))
}

/// Whether `binary` is under `installs/<tool>/<version>/`, its tool named as
/// mise names Postal: `github-kryptamine-postal`. Started from outside a
/// shell, Postal may not see the variables that say where mise keeps it.
fn in_installs(binary: &Path) -> bool {
    let named = |dir: &Path, test: fn(&str) -> bool| {
        dir.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(test)
    };
    binary
        .ancestors()
        .skip(2)
        .zip(binary.ancestors().skip(3))
        .any(|(tool, dir)| {
            named(tool, |name| name.ends_with("postal")) && named(dir, |name| name == "installs")
        })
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
