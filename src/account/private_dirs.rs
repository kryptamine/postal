use std::{
    fs::{self, DirBuilder, Permissions},
    io,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
};

use super::xdg;

const MODE: u32 = 0o700;

/// Makes each of Postal's own directories readable by the owner alone,
/// creating the missing ones: they hold the mail, its log and the secrets.
pub fn tighten() -> Vec<(PathBuf, io::Error)> {
    [
        xdg::config_dir,
        xdg::state_dir,
        xdg::cache_dir,
        xdg::data_dir,
    ]
    .into_iter()
    .filter_map(|dir| dir().ok())
    .filter_map(|dir| private(&dir).err().map(|error| (dir, error)))
    .collect()
}

fn private(dir: &Path) -> io::Result<()> {
    if let Some(parent) = dir.parent() {
        fs::create_dir_all(parent)?;
    }

    match DirBuilder::new().mode(MODE).create(dir) {
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        created => return created,
    }

    fs::set_permissions(dir, Permissions::from_mode(MODE))
}
