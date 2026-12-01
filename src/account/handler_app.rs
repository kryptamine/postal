use std::{
    error::Error,
    path::{Path, PathBuf},
    process::Command,
};

use crate::account::{postal_app, removed::removed, run::run, xdg};

pub const CHOOSES_TERMINAL: bool = true;

/// The preference domains that name the postal run for a link: the app's,
/// and the one it had before it sent notifications.
const DOMAINS: [&str; 2] = ["dev.postalmail.app", "dev.postalmail.mailto"];

/// The app is installed for notifications too: it is the handler only
/// while its preferences name a postal.
pub fn is_set_up() -> bool {
    linked_postal().is_some()
}

/// Unpacks Postal.app into `~/Applications`, then has it make itself the
/// handler, running `postal` for each link.
pub fn install(postal: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let app = postal_app::unpack()?;
    register(postal)?;
    Ok(app)
}

/// Has the installed app make itself the handler, running `postal`.
pub fn register(postal: &Path) -> Result<(), Box<dyn Error>> {
    let mut register = Command::new(postal_app::executable()?);
    register.arg("register").arg(postal);
    run(register)
}

/// Has the app give the links back to the handler it replaced, then
/// deletes it.
pub fn remove() -> Result<Option<PathBuf>, Box<dyn Error>> {
    let app = postal_app::path()?;
    if !app.exists() {
        return Ok(None);
    }

    let mut unregister = Command::new(postal_app::executable()?);
    unregister.arg("unregister");
    // Gone, the app hands no link to Postal even when unregister failed.
    let unregistered = run(unregister);
    removed(&app)?;
    unregistered?;
    Ok(Some(app))
}

/// The postal the app runs for a mailto: link, when it is the handler.
pub fn linked_postal() -> Option<PathBuf> {
    let preferences = xdg::home_dir().ok()?.join("Library/Preferences");
    DOMAINS.iter().find_map(|domain| {
        // A path, not a domain, so `HOME` decides whose preferences these are.
        let output = Command::new("defaults")
            .arg("read")
            .arg(preferences.join(domain))
            .arg("postal")
            .output()
            .ok()?;
        let postal = String::from_utf8(output.stdout).ok()?;
        let postal = postal.trim();
        (output.status.success() && !postal.is_empty()).then(|| PathBuf::from(postal))
    })
}
