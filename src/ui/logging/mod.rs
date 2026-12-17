//! The log file: `postal.log` in the state directory, one run per file.

mod capped_file;

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

use tracing_appender::non_blocking::{NonBlockingBuilder, WorkerGuard};
use tracing_subscriber::EnvFilter;

use self::capped_file::CappedFile;

const CAP: u64 = 10 * 1024 * 1024;

/// Lines waiting for the writer thread, past which a line is lost. Their
/// slots are allocated up front: the default, 128,000, takes 4 MB.
const WAITING: usize = 8192;

/// Flushing drops the guard, which waits for the writer thread to drain.
static GUARD: Mutex<Option<WorkerGuard>> = Mutex::new(None);

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{}: {source}", .path.display())]
    Open { path: PathBuf, source: io::Error },
    #[error("POSTAL_LOG: {0}")]
    Filter(String),
}

pub fn path(state_dir: &Path) -> PathBuf {
    state_dir.join("postal.log")
}

/// Moves the previous run's log to `postal.log.1` and starts a new one.
/// `POSTAL_LOG` overrides `verbosity`; `RUST_LOG` is never read.
pub fn init(path: &Path, verbosity: usize) -> Result<(), Error> {
    let filter = match std::env::var("POSTAL_LOG") {
        Ok(directives) => {
            EnvFilter::try_new(directives).map_err(|e| Error::Filter(e.to_string()))?
        }
        Err(_) => EnvFilter::new(match verbosity {
            0 => "info",
            1 => "debug",
            _ => "trace",
        }),
    };

    let open_error = |source| Error::Open {
        path: path.to_owned(),
        source,
    };

    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(open_error)?;
    }

    match fs::rename(path, previous(path)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(open_error(e)),
        _ => {}
    }

    let file = fs::File::create(path).map_err(open_error)?;
    let (writer, guard) = NonBlockingBuilder::default()
        .buffered_lines_limit(WAITING)
        .finish(CappedFile::new(file, cap()));
    // Without the `tracing-log` bridge, `log` records are dropped: async-imap's
    // trace logs the sign-in with the access token in clear.
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(writer)
        .with_ansi(false)
        .init();
    *GUARD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(guard);
    Ok(())
}

/// Writes out every event logged so far; later events are lost.
pub fn flush() {
    let guard = GUARD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    drop(guard);
}

fn previous(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".1");
    PathBuf::from(name)
}

/// Tests set `POSTAL_LOG_CAP` in bytes: 10 MB is too slow to fill through a pty.
fn cap() -> u64 {
    std::env::var("POSTAL_LOG_CAP")
        .ok()
        .and_then(|bytes| bytes.parse().ok())
        .unwrap_or(CAP)
}
