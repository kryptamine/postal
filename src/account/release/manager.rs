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

        mise_installs()
            .filter_map(|dir| dir.canonicalize().ok())
            .any(|dir| binary.starts_with(dir))
            .then_some(Self::Mise)
    }

    pub const fn upgrade(self) -> &'static str {
        match self {
            Self::Homebrew => "brew upgrade postal",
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

/// Every place mise may keep its tools: started from outside a shell,
/// Postal may not see the variables mise was run with.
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
