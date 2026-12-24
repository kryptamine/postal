use std::{
    ffi::OsStr,
    io::{self, Read, Write},
    process::ExitCode,
    sync::mpsc,
    thread,
    time::Duration,
};

use crate::{
    render::cell_grid::CellGrid, render::final_rows, render::litehtml, render::memory_limit,
    render::spare_process,
};

/// The first argument that makes `postal` the layout process.
pub const ARG: &str = "__lay-out";
/// Far past what any mail takes, about 0.2 s for 400 KB; past it the
/// engine is taken to hang, and the process is killed.
const TIMEOUT: Duration = Duration::from_secs(5);

/// `html` laid out `cols` cells wide in a process of its own: litehtml's
/// memory is not handed back to the system after a document, and a crash
/// on hostile mail ends only that process. See ADR 0006.
pub fn lay_out(html: &str, cols: u16) -> Option<CellGrid> {
    let mut child = spare_process::take()
        .inspect_err(|error| tracing::warn!("starting the layout process failed: {error}"))
        .ok()?;

    let mut stdout = child.stdout.take()?;
    let (done, output) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let read = stdout.read_to_end(&mut bytes).map(|_| bytes);
        done.send(read).ok();
    });

    // The child reads all of it before it writes anything, and dropping
    // stdin closes it, which ends the HTML.
    let written = child.stdin.take().map(|mut stdin| {
        stdin.write_all(&cols.to_le_bytes())?;
        stdin.write_all(html.as_bytes())
    });

    // After the HTML is handed over, so starting it delays no layout.
    spare_process::keep();
    let bytes = output.recv_timeout(TIMEOUT).ok().and_then(Result::ok);
    if bytes.is_none() {
        child.kill().ok();
    }

    let status = child.wait().ok()?;
    if !status.success() || !matches!(written, Some(Ok(()))) {
        tracing::warn!("the layout process failed: {status}");
        return None;
    }

    CellGrid::decode(&bytes?)
}

/// The layout process's whole run, when `postal` was started as one; ADR 0006
/// has its forms. A bare `<cols>` stays: an open Postal of an older Release
/// whose binary was replaced starts this one so.
pub fn serve() -> Option<ExitCode> {
    let mut args = std::env::args_os().skip(1);
    if args.next()? != ARG {
        return None;
    }

    // The form goes before the cols, so a build without it fails on it.
    let first = args.next();
    let form: Option<fn(&CellGrid) -> String> = match first.as_deref().and_then(OsStr::to_str) {
        Some("text") => Some(CellGrid::text),
        Some("final") => Some(final_rows::text),
        Some("roles") => Some(final_rows::roles),
        _ => None,
    };

    let cols = if first
        .as_deref()
        .is_some_and(|arg| arg == spare_process::ARG)
    {
        let mut cols = [0; 2];
        if io::stdin().read_exact(&mut cols).is_err() {
            return Some(ExitCode::SUCCESS);
        }

        Some(u16::from_le_bytes(cols))
    } else {
        let cols = if form.is_some() { args.next() } else { first };
        cols.and_then(|cols| cols.to_str()?.parse().ok())
    };

    let mut html = String::new();
    let grid = cols
        .filter(|_| io::stdin().read_to_string(&mut html).is_ok())
        .and_then(|cols| {
            // Not before the HTML is here: a spare process waits for hours.
            memory_limit::keep();
            litehtml::lay_out(&html, cols)
        });
    let bytes =
        grid.map(|grid| form.map_or_else(|| grid.encode(), |form| form(&grid).into_bytes()));

    let written = bytes.is_some_and(|bytes| io::stdout().write_all(&bytes).is_ok());
    Some(if written {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
