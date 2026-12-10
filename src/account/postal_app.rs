use std::{error::Error, fmt::Write as _, fs, path::PathBuf, process::Command, sync::Mutex};

use crate::account::{handler_app, removed::removed, run::run, xdg};

/// The app `make launcher` builds; empty in a build without it.
const LAUNCHER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/launcher.zip"));
/// The app's name in the launcher's zip, and in `~/Applications`.
const APP: &str = "Postal.app";
const EXECUTABLE: &str = "Contents/MacOS/postal-mailto";

/// Held while the app is checked or unpacked, as notifications come on
/// threads of their own.
static UNPACKING: Mutex<()> = Mutex::new(());

/// `~/Applications/Postal.app`.
pub fn path() -> Result<PathBuf, xdg::NoHome> {
    Ok(xdg::home_dir()?.join("Applications").join(APP))
}

/// Whether this build carries the app, or one is installed to use.
pub fn available() -> bool {
    !LAUNCHER.is_empty() || executable().is_ok_and(|path| path.exists())
}

/// The app's executable, once the installed app is the one this build
/// carries: unpacked again when it differs, then made the mailto: handler
/// again when it was one.
pub fn current() -> Result<PathBuf, Box<dyn Error>> {
    let _unpacking = UNPACKING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let executable = executable()?;
    let unpacked = executable.exists() && fs::read_to_string(stamp()?).ok() == Some(digest());
    if LAUNCHER.is_empty() || unpacked {
        return Ok(executable);
    }

    let postal = handler_app::linked_postal();
    unpack()?;
    if let Some(postal) = postal {
        handler_app::register(&postal)?;
    }

    Ok(executable)
}

/// Unpacks the app this build carries into `~/Applications`, over any there.
pub fn unpack() -> Result<PathBuf, Box<dyn Error>> {
    if LAUNCHER.is_empty() {
        return Err("built without Postal.app: `make install` adds it".into());
    }

    let app = path()?;
    let dir = app.parent().ok_or("~/Applications has no parent")?;
    fs::create_dir_all(dir)?;
    let zip = dir.join(format!(".postal-launcher-{}.zip", std::process::id()));
    fs::write(&zip, LAUNCHER)?;
    removed(&app)?;
    let mut ditto = Command::new("ditto");
    ditto.args(["-x", "-k"]).arg(&zip).arg(dir);
    let unpacked = run(ditto);
    fs::remove_file(&zip)?;
    unpacked?;

    let stamp = stamp()?;
    if let Some(dir) = stamp.parent() {
        fs::create_dir_all(dir)?;
    }

    fs::write(stamp, digest())?;
    Ok(app)
}

pub fn executable() -> Result<PathBuf, xdg::NoHome> {
    Ok(path()?.join(EXECUTABLE))
}

/// Where the digest of the app last unpacked is kept: `~/Applications`
/// is the user's, and a file inside the app would break its signature.
fn stamp() -> Result<PathBuf, xdg::NoHome> {
    Ok(xdg::state_dir()?.join("postal-app.sha256"))
}

fn digest() -> String {
    aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, LAUNCHER)
        .as_ref()
        .iter()
        .fold(String::new(), |mut hex, byte| {
            write!(hex, "{byte:02x}").ok();
            hex
        })
}
