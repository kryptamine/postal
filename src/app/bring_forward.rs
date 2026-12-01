use std::{
    error::Error,
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    process::Command,
};

use crate::account::run;

/// Brings the terminal app with the bundle identifier `terminal` forward,
/// then has herdr show Postal's workspace, tab and pane: `pane.focus` alone
/// leaves another workspace showing (ADR 0041).
pub fn run(terminal: Option<&str>, herdr: Option<&[String]>) -> Result<(), Box<dyn Error>> {
    if let Some(terminal) = terminal {
        let mut open = Command::new("open");
        open.args(["-b", terminal]);
        run::run(open)?;
    }

    if let Some([socket, workspace, tab, pane]) = herdr {
        focus(socket, "workspace.focus", "workspace_id", workspace)?;
        focus(socket, "tab.focus", "tab_id", tab)?;
        focus(socket, "pane.focus", "pane_id", pane)?;
    }

    Ok(())
}

/// One request on a connection of its own, as herdr's CLI sends them.
fn focus(socket: &str, method: &str, key: &str, id: &str) -> Result<(), Box<dyn Error>> {
    let mut stream = UnixStream::connect(socket)?;
    let request = serde_json::json!({ "id": "postal", "method": method, "params": { key: id } });
    writeln!(stream, "{request}")?;
    let mut answer = String::new();
    BufReader::new(stream).read_line(&mut answer)?;
    let answer: serde_json::Value = serde_json::from_str(&answer)?;
    if let Some(error) = answer.get("error") {
        return Err(format!("herdr {method}: {error}").into());
    }

    Ok(())
}
