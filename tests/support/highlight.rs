//! Highlighting a mail with the mouse, and what of it reached the clipboard.

use std::{fs, thread, time::Duration};

use termlens::{Key, MouseButton, Screen, Terminal};

use super::{
    browser::Browser,
    fake_body::FakeBody,
    fake_imap::{FakeImap, FakeMessage},
    home::Home,
    picker::picked,
};

pub fn spawn_with(home: &Home, browser: &Browser, env: &[(&str, &str)]) -> Terminal {
    let builder = home.terminal().size(120, 30).env("PATH", browser.path());
    env.iter()
        .fold(builder, |builder, (name, value)| builder.env(name, value))
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

/// Postal on the one mail `body`, once `shown` is on screen.
pub fn open(body: FakeBody, shown: &str) -> (Terminal, FakeImap, Home, Browser) {
    let mail = FakeMessage::new("Ada", "Codes", "2024-11-18T09:00:00Z")
        .to("Me", "me@example.com")
        .body(body);
    let server = FakeImap::start(vec![mail]);
    let home = Home::for_server(&server);
    let browser = Browser::new();
    let mut t = spawn_with(&home, &browser, &[]);
    t.wait_until(|s| find(s, shown).is_some()).unwrap();
    (t, server, home, browser)
}

/// The first column right of the Message List.
pub fn left(screen: &Screen) -> u16 {
    if screen.row_text(0).contains("Inbox") {
        42
    } else {
        0
    }
}

/// Where the first `needle` right of the Message List starts, as (column,
/// row).
pub fn find(screen: &Screen, needle: &str) -> Option<(u16, u16)> {
    let needle: Vec<char> = needle.chars().collect();
    (1..screen.rows()).find_map(|row| {
        let text: Vec<char> = screen.row_text(row).chars().collect();
        let col = (usize::from(left(screen))..text.len())
            .find(|&col| text[col..].starts_with(&needle))?;
        Some((u16::try_from(col).unwrap(), row))
    })
}

pub fn at(screen: &Screen, needle: &str) -> (u16, u16) {
    find(screen, needle).unwrap_or_else(|| panic!("no {needle:?} in\n{screen}"))
}

/// Presses on the first letter of `from` and releases on the last of `to`.
pub fn drag(t: &mut Terminal, from: &str, to: &str) {
    t.wait_until(|s| find(s, from).is_some() && find(s, to).is_some())
        .unwrap();
    let (col, row) = at(&t.screen(), from);
    let (to_col, to_row) = at(&t.screen(), to);
    let last = to_col + u16::try_from(to.chars().count()).unwrap() - 1;
    t.drag(MouseButton::Left, col, row, last, to_row).unwrap();
}

pub fn copied(t: &mut Terminal, text: &str) {
    let done = t.wait_until(|s| s.clipboard().and_then(|c| c.text()) == Some(text));
    let screen = t.screen();
    let holds = screen.clipboard().and_then(|c| c.text());
    assert!(done.is_ok(), "{holds:?}, not {text:?}, from\n{screen}");
}

pub fn clipboard(screen: &Screen) -> &str {
    screen
        .clipboard()
        .and_then(|c| c.text())
        .unwrap_or_default()
}

/// The text shown reversed right of the Message List, rows joined by `|`.
pub fn highlighted(screen: &Screen) -> String {
    let rows = (0..screen.rows() - 1).map(|row| {
        (left(screen)..screen.cols())
            .filter_map(|col| screen.cell(row, col))
            .filter(|cell| cell.style().reverse)
            .map(|cell| match cell.contents() {
                "" if cell.is_wide_continuation() => "",
                "" => " ",
                text => text,
            })
            .collect::<String>()
    });
    rows.filter(|row| !row.is_empty())
        .collect::<Vec<_>>()
        .join("|")
}

pub fn clicks(t: &mut Terminal, times: usize, (col, row): (u16, u16)) {
    for _ in 0..times {
        t.click(col, row).unwrap();
    }
}

/// Longer than two clicks of a double click are apart.
pub fn rest() {
    thread::sleep(Duration::from_millis(500));
}

pub const LONG: &str =
    "https://example.com/verify?token=0123456789abcdef0123456789abcdef0123456789abcdef0123456789";

/// Everything of the mail from the first `from` to the last row of the pane.
pub fn copy_from(t: &mut Terminal, from: &str) {
    let (col, row) = at(&t.screen(), from);
    t.drag(MouseButton::Left, col, row, 118, 29).unwrap();
}

/// A mail `editor` wrote, once `waiting` says where it is.
pub fn write(home: &Home, editor: impl Fn(&str) -> String, waiting: &str) -> Terminal {
    let written = home.xdg_config_home().join("written");
    let long = "word ".repeat(30);
    let rows: Vec<String> = (1..=40).map(|n| format!("Row {n:02}")).collect();
    let text = format!(
        "To: bob@example.com\nSubject: Long {long}end\n\nSome {long}end\nsame part\n\n{LONG}{LONG}\n\n{}\n",
        rows.join("\n\n")
    );
    fs::write(&written, text).unwrap();
    let mut t = home
        .terminal()
        .size(100, 30)
        .env("EDITOR", editor(&format!("cp '{}'", written.display())))
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Hello")).unwrap();
    t.send(Key::Char('c')).unwrap();
    t.wait_until(|s| s.contains(waiting)).unwrap();
    t
}

pub fn open_local(t: &mut Terminal) {
    t.send(Key::Char('f')).unwrap();
    t.send_str("local").unwrap();
    t.wait_until(|s| picked(s).first().is_some_and(|f| f == "Local Drafts"))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains(" Local Drafts ") && s.contains("Long"))
        .unwrap();
    t.send(Key::Enter).unwrap();
}

pub fn hello() -> Vec<FakeMessage> {
    vec![FakeMessage::new("Ada", "Codes", "2024-11-18T09:00:00Z").body(FakeBody::plain("Hello"))]
}
