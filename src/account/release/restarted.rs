use std::{fs, path::PathBuf};

use crate::account::{atomic_file, xdg};

/// What the TUI leaves for the process it restarts as, once a Release is
/// installed: the version, and whether the terminal had focus, if it said.
pub struct Restarted {
    pub version: String,
    pub focused: Option<bool>,
}

impl Restarted {
    pub fn write(&self) {
        let Some(path) = path() else {
            return;
        };

        let focus = match self.focused {
            Some(true) => "focused",
            Some(false) => "unfocused",
            None => "unknown",
        };

        let text = format!("{}\n{focus}\n", self.version);
        if let Err(error) = atomic_file::write(&path, text.as_bytes(), 0o600) {
            tracing::warn!("{}: {error}", path.display());
        }
    }

    /// What the process before this one left, read once: the file goes.
    pub fn take() -> Option<Self> {
        let path = path()?;
        let text = fs::read_to_string(&path).ok()?;
        fs::remove_file(&path).ok();
        let mut lines = text.lines();
        let version = lines.next()?.to_owned();
        let focused = match lines.next() {
            Some("focused") => Some(true),
            Some("unfocused") => Some(false),
            _ => None,
        };

        Some(Self { version, focused })
    }
}

fn path() -> Option<PathBuf> {
    Some(xdg::state_dir().ok()?.join("release-installed"))
}
