use std::{
    fs,
    path::{Path, PathBuf},
};

const DOWNLOAD: &str = "XDG_DOWNLOAD_DIR";

/// The download directory `user-dirs.dirs` in `config_home` names, the file
/// `xdg-user-dirs` writes; `None` without the file or such a line.
pub(super) fn download_dir(config_home: &Path, home: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(config_home.join("user-dirs.dirs")).ok()?;
    // The file is shell: the last assignment wins.
    text.lines()
        .filter_map(|line| assigned_download_dir(line, home))
        .next_back()
}

/// The path of a `XDG_DOWNLOAD_DIR="$HOME/..."` or `="/..."` line, the
/// only two forms allowed; a backslash escapes the next character.
fn assigned_download_dir(line: &str, home: &Path) -> Option<PathBuf> {
    let rest = line.trim_start().strip_prefix(DOWNLOAD)?.trim_start();
    let quoted = rest.strip_prefix('=')?.trim_start().strip_prefix('"')?;
    let (base, quoted) = match quoted.strip_prefix("$HOME") {
        Some(after) if after.starts_with(['/', '"']) => (home.to_owned(), after),
        _ if quoted.starts_with('/') => (PathBuf::from("/"), quoted),
        _ => return None,
    };

    let mut path = String::new();
    let mut chars = quoted.chars();
    loop {
        match chars.next()? {
            '"' => break,
            '\\' => path.push(chars.next()?),
            c => path.push(c),
        }
    }

    Some(base.join(path.trim_start_matches('/')))
}
