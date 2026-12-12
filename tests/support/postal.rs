use termlens::Terminal;

use super::home::Home;

/// The TUI on `home`, at 120×30: the Message List beside the Preview.
pub fn postal(home: &Home) -> Terminal {
    home.terminal()
        .size(120, 30)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}
