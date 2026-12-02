//! The frame follows the terminal's size, which Postal keeps between frames
//! and asks again only once the terminal is resized.

use std::path::Path;

use crate::support;

use support::{
    fake_body::FakeBody,
    fake_imap::{FakeImap, FakeMessage},
    home::Home,
    pager::{main_screen, previewed},
};
use termlens::{Key, Screen, Terminal};

fn message() -> FakeMessage {
    FakeMessage::new("Ada Lovelace", "Weekly notes", "2024-11-18T09:00:00Z")
        .body(FakeBody::plain("See you soon."))
}

/// Whether the frame's borders reach the last column and the last row.
fn fills(screen: &Screen, cols: u16, rows: u16) -> bool {
    let width = |row: u16| screen.row_text(row).trim_end().chars().count();
    screen.rows() == rows && width(0) == usize::from(cols) && width(rows - 2) == usize::from(cols)
}

fn postal(home: &Home, pager: &str) -> Terminal {
    let mut t = home
        .terminal()
        .size(80, 24)
        .env("PAGER", Path::new(pager))
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(previewed).unwrap();
    assert!(fills(&t.screen(), 80, 24), "{}", t.screen());
    t
}

#[test]
fn a_resized_terminal_is_drawn_at_its_new_size() {
    let server = FakeImap::start(vec![message()]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, "cat");

    t.resize(120, 30).unwrap();
    t.wait_until(|s| fills(s, 120, 30)).unwrap();
    t.resize(60, 20).unwrap();
    t.wait_until(|s| fills(s, 60, 20)).unwrap();
    support::quit(t);
}

// A resize while a program has the terminal still reaches the TUI once it
// takes the terminal back.
#[test]
fn a_terminal_resized_under_the_pager_is_drawn_at_its_new_size() {
    let server = FakeImap::start(vec![message()]);
    let home = Home::for_server(&server);
    let mut t = postal(
        &home,
        "cat > /dev/null; printf 'pager done'; read answer < /dev/tty",
    );

    t.send(Key::Char('|')).unwrap();
    t.wait_until(|s| !s.alternate_screen() && s.contains("pager done"))
        .unwrap();
    t.resize(120, 30).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| main_screen(s) && fills(s, 120, 30))
        .unwrap();
    support::quit(t);
}
