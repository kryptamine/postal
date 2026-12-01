use std::{env, ffi::OsString};

/// The command Postal.app runs on a click on a notification: this postal,
/// told the terminal app and, inside herdr, Postal's pane (ADR 0041).
/// Empty when this postal cannot find itself.
pub fn click_command() -> Vec<OsString> {
    let Ok(postal) = env::current_exe() else {
        return Vec::new();
    };

    let mut command = vec![postal.into(), "bring-forward".into()];
    // macOS sets it for whatever an app starts, the terminal's shell included.
    if let Some(terminal) = env::var_os("__CFBundleIdentifier") {
        command.extend(["--terminal".into(), terminal]);
    }

    let herdr: Option<Vec<OsString>> = [
        "HERDR_SOCKET_PATH",
        "HERDR_WORKSPACE_ID",
        "HERDR_TAB_ID",
        "HERDR_PANE_ID",
    ]
    .into_iter()
    .map(env::var_os)
    .collect();
    if let Some(herdr) = herdr {
        command.push("--herdr".into());
        command.extend(herdr);
    }

    command
}
