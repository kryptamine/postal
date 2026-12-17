use std::{
    io,
    process::{Child, Command, Stdio},
    sync::{Mutex, PoisonError},
};

use crate::render::render_process;

/// The argument after `__lay-out` of a process told its cols on stdin,
/// so it can be started before they are known.
pub const ARG: &str = "spare";

static SPARE: Mutex<Option<Child>> = Mutex::new(None);

/// The layout process kept waiting, or a new one when there is none or it
/// has died: a Ctrl-C in `$EDITOR` reaches it too.
pub fn take() -> io::Result<Child> {
    let spare = SPARE.lock().unwrap_or_else(PoisonError::into_inner).take();
    let alive = spare.and_then(|mut spare| matches!(spare.try_wait(), Ok(None)).then_some(spare));
    alive.map_or_else(start, Ok)
}

/// Starts the process the next `take` finds waiting, unless one is; it ends
/// when its stdin closes, so however Postal exits, none outlives it.
pub fn keep() {
    let mut spare = SPARE.lock().unwrap_or_else(PoisonError::into_inner);
    if spare.is_some() {
        return;
    }

    match start() {
        Ok(child) => *spare = Some(child),
        Err(error) => tracing::warn!("starting a spare layout process failed: {error}"),
    }
}

fn start() -> io::Result<Child> {
    Command::new(std::env::current_exe()?)
        .args([render_process::ARG, ARG])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
}
