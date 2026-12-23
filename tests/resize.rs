//! The frame follows the terminal's size, which Postal keeps between frames
//! and asks again only once the terminal is resized.

use std::path::Path;

use crate::support;

use support::{
    fake_body::FakeBody,
    fake_imap::{FakeImap, FakeMessage},
    home::Home,
    pager::{main_screen, previewed},
    picker::picker,
};
use termlens::{Key, Screen, Terminal, TerminalBuilder};

fn message() -> FakeMessage {
    FakeMessage::new("Ada Lovelace", "Weekly notes", "2024-11-18T09:00:00Z")
        .body(FakeBody::plain("See you soon."))
}

/// Whether the frame's top and bottom borders reach the last column; the
/// hint line sits below the bottom one.
fn fills(screen: &Screen, cols: u16, rows: u16) -> bool {
    let width = |row: u16| screen.row_text(row).trim_end().chars().count();
    let bottom = rows - 2;
    screen.rows() == rows && width(0) == usize::from(cols) && width(bottom) == usize::from(cols)
}

/// Postal from `terminal` at 80×24, its Preview in.
fn started(terminal: TerminalBuilder) -> Terminal {
    let mut t = terminal
        .size(80, 24)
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
    let mut t = started(home.terminal());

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
    let pager = "cat > /dev/null; printf 'pager done'; read answer < /dev/tty";
    let mut t = started(home.terminal().env("PAGER", Path::new(pager)));

    t.send(Key::Char('|')).unwrap();
    t.wait_until(|s| !s.alternate_screen() && s.contains("pager done"))
        .unwrap();
    t.resize(120, 30).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| main_screen(s) && fills(s, 120, 30))
        .unwrap();
    support::quit(t);
}

// Taking the screen asks the terminal for its background, which a silent
// terminal answers only by a timeout; a resize then comes before any event.
#[test]
fn a_terminal_resized_while_postal_starts_is_drawn_at_its_new_size() {
    let server = FakeImap::start(vec![message()]);
    let home = Home::for_server(&server);
    let mut t = home
        .terminal()
        .size(80, 24)
        .answer_queries(false)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(Screen::alternate_screen).unwrap();
    t.resize(120, 30).unwrap();
    t.wait_until(|s| s.contains("See you soon") && fills(s, 120, 30))
        .unwrap();
    support::quit(t);
}

// Only a layer laid out at the old width closes on a resize: the Folder
// Picker is drawn anew at the new one.
#[test]
fn the_folder_picker_stays_open_across_a_resize() {
    let server = FakeImap::start(vec![message()]);
    let home = Home::for_server(&server);
    let mut t = started(home.terminal());
    t.send(Key::Char('f')).unwrap();
    t.wait_until(|s| picker(s).iter().any(|r| r.starts_with("Inbox")))
        .unwrap();

    t.resize(120, 30).unwrap();
    t.wait_until(|s| fills(s, 120, 30) && picker(s).iter().any(|r| r.starts_with("Inbox")))
        .unwrap();
    support::quit(t);
}

// Twenty columns are the least that hold a Message List beside its
// Preview, which then sits below it; one fewer, the list says so alone.
#[test]
fn the_preview_shows_from_twenty_columns() {
    let server = FakeImap::start(vec![message()]);
    let home = Home::for_server(&server);
    for (cols, panes) in [(20, 2), (19, 0)] {
        let mut t = home
            .terminal()
            .size(cols, 24)
            .spawn(env!("CARGO_BIN_EXE_postal"))
            .unwrap();
        let tops = |s: &Screen| {
            (0..s.rows())
                .filter(|&r| s.row_text(r).starts_with('┌'))
                .count()
        };
        t.wait_until(|s| tops(s) == panes && (s.contains("Ada") || s.contains("too small")))
            .unwrap();
        support::quit(t);
    }
}

// A key that comes with a resize is read at once, not with the key after it.
#[test]
fn a_key_that_comes_with_a_resize_is_not_lost() {
    let server = FakeImap::start(vec![message()]);
    let home = Home::for_server(&server);
    let mut t = started(home.terminal());
    // The two meet in one read of the terminal only now and then.
    for round in 0..100 {
        t.resize(if round % 2 == 0 { 100 } else { 80 }, 24).unwrap();
        t.send(Key::Char('f')).unwrap();
        t.wait_until(|s| !picker(s).is_empty()).unwrap();
        support::escape(&mut t, |s| picker(s).is_empty());
    }

    support::quit(t);
}
