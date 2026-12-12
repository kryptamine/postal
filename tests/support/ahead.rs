use std::path::{Path, PathBuf};

/// `PATH` with `dir` ahead of it, so the commands in `dir` are found first.
pub fn ahead(dir: &Path) -> PathBuf {
    let rest = std::env::var_os("PATH").unwrap();
    let mut paths = vec![dir.to_owned()];
    paths.extend(std::env::split_paths(&rest));
    std::env::join_paths(paths).unwrap().into()
}
