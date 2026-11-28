use std::{
    fs::{File, OpenOptions},
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static WRITES: AtomicU64 = AtomicU64::new(0);

/// Replaces `path` with `contents` by a rename, so a reader sees the old file
/// or the new one, never a torn one. A link is followed, to replace the file
/// it names; `mode` applies before any byte is written.
pub fn write(path: &Path, contents: &[u8], mode: u32) -> io::Result<()> {
    let path = followed(path);
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(dir)?;
    // Named per process and write, as two writers of one file would share
    // a fixed name and rename each other's half-written file.
    let mut name = path.file_name().unwrap_or_default().to_owned();
    let n = WRITES.fetch_add(1, Ordering::Relaxed);
    name.push(format!(".{}-{n}.tmp", std::process::id()));
    let temporary = dir.join(name);
    let written = replace(&temporary, &path, contents, mode);
    if written.is_err() {
        // Gone already once the rename is done.
        std::fs::remove_file(&temporary).ok();
    }

    written
}

/// The file a link at `path` names, else `path`.
fn followed(path: &Path) -> PathBuf {
    if path.is_symlink() {
        std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
    } else {
        path.to_owned()
    }
}

fn replace(temporary: &Path, path: &Path, contents: &[u8], mode: u32) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(temporary)?;
    file.write_all(contents)?;
    file.sync_all()?;
    rename(temporary, path)
}

/// Renames `from` to `to` and syncs their directory, so a power loss
/// cannot bring the old name back.
pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::rename(from, to)?;
    File::open(to.parent().unwrap_or_else(|| Path::new(".")))?.sync_all()
}
