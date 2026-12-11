use std::{fs, path::PathBuf};

use crate::account::{atomic_file, release::version::Version, xdg};

/// The Release whose archive failed its sha256 or its signature: neither
/// the TUI nor `postal update` downloads it again.
pub fn path() -> Option<PathBuf> {
    Some(xdg::state_dir().ok()?.join("release-refused"))
}

pub fn is_refused(version: Version) -> bool {
    let refused = path().and_then(|path| fs::read_to_string(path).ok());
    refused.is_some_and(|text| text.trim() == version.to_string())
}

pub fn refuse(version: Version) {
    let Some(path) = path() else {
        return;
    };

    if let Err(error) = atomic_file::write(&path, format!("{version}\n").as_bytes(), 0o600) {
        tracing::warn!("{}: {error}", path.display());
    }
}
