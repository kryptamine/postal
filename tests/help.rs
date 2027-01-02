//! The hint line along the bottom, the `?` popup over the panes, and the
//! Toasts in the hint line's right slot.

use crate::support;

use std::{fmt::Write, time::Duration};

use support::{
    escape,
    fake_body::FakeBody,
    fake_imap::{FakeImap, FakeMessage, Stall},
    home::Home,
    picker::show,
    quit,
    screen::hint_line,
    settled, wait_for,
};
use termlens::{Key, Screen, Terminal};

fn postal(home: &Home, (cols, rows): (u16, u16)) -> Terminal {
    home.terminal()
        .size(cols, rows)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

fn two_messages() -> Vec<FakeMessage> {
    vec![
        FakeMessage::new("Ada", "Older", "2024-11-17T09:00:00Z")
            .body(FakeBody::plain("Older body")),
        FakeMessage::new("Bob", "Newer", "2024-11-18T09:00:00Z")
            .body(FakeBody::plain("Newer body")),
    ]
}

fn loaded(screen: &Screen) -> bool {
    screen.contains(" · 1/")
}

fn popup_open(screen: &Screen) -> bool {
    screen.contains(" Help ") && screen.contains("esc close")
}

/// `postal` once its sync idles: a Cache from an earlier run shows before
/// the connection does, with nothing on screen to say that one is coming.
fn idling(server: &FakeImap, home: &Home, size: (u16, u16)) -> Terminal {
    server.forget_last_run();
    let t = postal(home, size);
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    t
}

#[test]
fn the_hint_line_drops_entries_from_the_right_and_keeps_help() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let mut lines = String::new();
    for cols in [100, 62, 61, 40, 20, 9] {
        let mut t = idling(&server, &home, (cols, 12));
        let screen = t
            .snapshot_after(|s| hint_line(s).contains("help") && settled(s))
            .unwrap();
        writeln!(lines, "{cols:>3} |{}|", hint_line(&screen)).unwrap();
        quit(t);
    }

    insta::assert_snapshot!(lines);
}

// Keys must stand out from their dimmed descriptions.
#[test]
fn hint_keys_are_bold_and_descriptions_dim() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let mut t = postal(&home, (80, 12));
    let screen = t.snapshot_after(loaded).unwrap();
    quit(t);

    let row = screen.rows() - 1;
    let text = hint_line(&screen);
    let style = |needle: &str| {
        let col = text.find(needle).unwrap();
        *screen
            .cell(row, u16::try_from(col).unwrap())
            .unwrap()
            .style()
    };

    for key in ["j/k", "^d/^u", "enter", "?:"] {
        assert!(style(key).bold, "{key} is not bold");
        assert!(!style(key).dim, "{key} is dim");
    }

    for description in ["move", "scroll", "read", "help"] {
        assert!(style(description).dim, "{description} is not dim");
        assert!(!style(description).bold, "{description} is bold");
    }
}

// The hint line is of the panes: under a popup, which names its own keys, it
// neither changes nor goes, only its keys lose their colour.
#[test]
fn a_popup_mutes_the_hint_line_and_leaves_it_in_place() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let mut t = postal(&home, (100, 30));
    t.wait_until(|s| loaded(s) && settled(s)).unwrap();
    let hints = |screen: &Screen| {
        let line = hint_line(screen);
        line.split_once("?: help").map(|(keys, _)| keys.to_owned())
    };
    let bright = |screen: &Screen| {
        let cell = screen.cell(screen.rows() - 1, 1).unwrap();
        cell.style().bold
    };

    let before = hints(&t.screen());
    assert!(before.is_some() && bright(&t.screen()), "{}", t.screen());
    for (key, keys) in [
        ('f', "enter open · esc close"),
        (
            ',',
            "tab section · L sign in · d unlink · ↑↓ select · ? help · esc close",
        ),
        ('?', "/ filter · j/k scroll · esc close"),
    ] {
        t.send(Key::Char(key)).unwrap();
        let screen = t.snapshot_after(|s| s.contains(keys)).unwrap();
        assert_eq!(hints(&screen), before, "{screen}");
        assert!(!bright(&screen), "{screen}");
        escape(&mut t, |s| !s.contains(keys));
        t.wait_until(bright).unwrap();
    }

    quit(t);
}

#[test]
fn the_help_popup_lists_the_keymap_by_group() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    // The tall one stops at the popup's cap and scrolls like the others.
    // Each waits for what its snapshot shows beside the popup, the body last.
    let sizes = [
        ("popup_80", (80, 24), "Newer body"),
        ("popup_44", (44, 18), " · 1/"),
        ("popup_tall", (80, 56), "Newer body"),
    ];
    for (name, size, shown) in sizes {
        let mut t = idling(&server, &home, size);
        t.wait_until(|s| loaded(s) && s.contains(shown) && settled(s))
            .unwrap();
        t.send(Key::Char('?')).unwrap();
        let screen = t.snapshot_after(popup_open).unwrap();
        insta::assert_snapshot!(name, screen);
        t.send(Key::Char('?')).unwrap();
        t.wait_until(|s| !popup_open(s)).unwrap();
        quit(t);
    }
}

// The keymap outgrows a short terminal: the last group is reached by
// scrolling rather than cut off.
#[test]
fn the_help_popup_scrolls_to_its_last_group() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let mut t = postal(&home, (80, 24));
    t.wait_until(loaded).unwrap();
    t.send(Key::Char('?')).unwrap();
    let screen = t.snapshot_after(popup_open).unwrap();
    assert!(!screen.contains("switch folder"), "{screen}");

    t.send(Key::Char('G')).unwrap();
    let screen = t.snapshot_after(|s| s.contains("switch folder")).unwrap();
    assert!(!screen.contains("next / previous message"), "{screen}");
    // At the bottom the thumb ends on the body's last row.
    let thumb = |row: u16| screen.row_text(row).contains('▐');
    assert!(thumb(18) && !thumb(4), "{screen}");
    t.send(Key::Char('g')).unwrap();
    t.wait_until(|s| s.contains("next / previous message"))
        .unwrap();
    t.send_str("jjj").unwrap();
    t.wait_until(|s| !s.contains("Navigate") && popup_open(s))
        .unwrap();
    quit_from_help(t);
}

/// The popup's body rows, the scrollbar left out, as drawn at 80x24.
fn body(screen: &Screen) -> Vec<String> {
    (4..19)
        .map(|row| {
            let text = screen.row_text(row);
            let inside = text.split('│').nth(2).unwrap_or_default();
            inside.replace('▐', "").trim().to_owned()
        })
        .collect()
}

// Each scrolling key moves the body by its own step and back: a row, or
// half the body's height.
#[test]
fn the_help_popup_scrolls_by_a_row_and_by_half_its_height() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let mut t = postal(&home, (80, 24));
    t.wait_until(|s| loaded(s) && settled(s)).unwrap();
    t.send(Key::Char('?')).unwrap();
    let rows = body(&t.snapshot_after(popup_open).unwrap());
    let mut top_after = |key: Key, row: usize| {
        t.send(key).unwrap();
        t.wait_until(|s| body(s)[0] == rows[row]).unwrap();
    };

    top_after(Key::Ctrl('j'), 1);
    top_after(Key::Ctrl('k'), 0);
    top_after(Key::Char('j'), 1);
    top_after(Key::Char('k'), 0);
    top_after(Key::Down, 1);
    top_after(Key::Up, 0);
    top_after(Key::Ctrl('d'), 7);
    top_after(Key::Ctrl('u'), 0);
    top_after(Key::PageDown, 7);
    top_after(Key::PageUp, 0);
    // A Ctrl key scrolls even while the filter is typed, rather than typing.
    top_after(Key::Char('/'), 0);
    top_after(Key::Ctrl('d'), 7);
    let screen = t.screen();
    assert!(!screen.contains("/d"), "{screen}");
    escape(&mut t, |s| s.contains("to filter by key"));
    quit_from_help(t);
}

#[test]
fn slash_filters_the_help_popup_and_esc_clears_the_filter() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let mut t = postal(&home, (80, 24));
    t.wait_until(loaded).unwrap();
    t.send(Key::Char('?')).unwrap();
    t.wait_until(popup_open).unwrap();

    // `q` goes into the filter while it is typed, closing nothing.
    t.send(Key::Char('/')).unwrap();
    t.send_str("ARCHIVE").unwrap();
    let screen = t
        .snapshot_after(|s| s.contains("/ARCHIVE") && !s.contains("Navigate"))
        .unwrap();
    assert!(screen.contains("archive"), "{screen}");
    assert!(!screen.contains("move to folder"), "{screen}");
    assert!(screen.contains("esc clear"), "{screen}");

    t.send_str("q").unwrap();
    t.wait_until(|s| s.contains("no key matches")).unwrap();
    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| s.contains("archive") && !s.contains("no key matches"))
        .unwrap();
    // `^u` empties the filter, as in every field, rather than scrolling.
    t.send(Key::Ctrl('u')).unwrap();
    t.wait_until(|s| s.contains("delete (in Trash") && s.contains("esc clear"))
        .unwrap();

    escape(&mut t, |s| {
        s.contains("Navigate") && s.contains("to filter by key")
    });

    // Enter keeps the filter, and the popup's keys work over it again.
    t.send(Key::Char('/')).unwrap();
    t.send_str("forward").unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("/forward") && s.contains("esc close"))
        .unwrap();
    t.send(Key::Char('q')).unwrap();
    t.wait_until(|s| !s.contains(" Help ")).unwrap();
    quit(t);
}

fn quit_from_help(mut t: Terminal) {
    // Not `popup_open`: a popup too small to draw its keys has no `esc close`.
    escape(&mut t, |s| !s.contains(" Help "));
    quit(t);
}

// `q` in the popup must not take the whole client down with it.
#[test]
fn q_and_esc_close_the_popup_without_quitting_and_other_keys_are_ignored() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let mut t = postal(&home, (100, 24));
    t.wait_until(|s| loaded(s) && s.contains(" 1/2 ")).unwrap();

    t.send(Key::Char('?')).unwrap();
    t.wait_until(popup_open).unwrap();
    t.send(Key::Char('j')).unwrap();
    t.send(Key::Ctrl('c')).unwrap();
    t.send(Key::Char('q')).unwrap();
    t.wait_until(|s| !popup_open(s)).unwrap();
    assert!(t.screen().contains(" 1/2 "), "{}", t.screen());

    t.send(Key::Char('?')).unwrap();
    t.wait_until(popup_open).unwrap();
    escape(&mut t, |s| !popup_open(s));

    // Esc on the main screen must not quit. The pause keeps the terminal
    // from reading Esc and the next key as one Alt chord.
    t.send(Key::Esc).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert!(t.screen().contains(" 1/2 "), "{}", t.screen());
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| s.contains(" 2/2 ")).unwrap();
    quit(t);
}

#[test]
fn a_toast_takes_the_right_slot_for_three_seconds() {
    let server = FakeImap::start(two_messages());
    server.stall(Stall::Body);
    let home = Home::for_server(&server);
    let mut t = postal(&home, (80, 12));
    t.wait_until(|s| loaded(s) && s.contains("Loading…"))
        .unwrap();

    t.send(Key::Char('|')).unwrap();
    let screen = t
        .snapshot_after(|s| hint_line(s).contains("not downloaded"))
        .unwrap();
    let line = hint_line(&screen);
    assert!(line.trim_end().ends_with("not downloaded"), "{line}");
    assert!(line.contains("?: help"), "{line}");
    // A notice, not an error: it takes the plain style, not the red.
    let col = u16::try_from(line.find("not downloaded").unwrap()).unwrap();
    let style = screen.cell(screen.rows() - 1, col).unwrap().style();
    assert_eq!(style.fg, termlens::Color::Default, "{style:?}");

    let shown = std::time::Instant::now();
    t.wait_until(|s| !hint_line(s).contains("not downloaded"))
        .unwrap();
    assert!(shown.elapsed() > Duration::from_secs(2), "gone too soon");
    server.release();
    quit(t);
}

// One body row is enough to draw the keys; a row less says the terminal is
// too small.
#[test]
fn the_help_popup_draws_down_to_one_body_row() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    for (rows, fits) in [(10, true), (9, false)] {
        let mut t = postal(&home, (80, rows));
        t.wait_until(loaded).unwrap();
        t.send(Key::Char('?')).unwrap();
        let screen = t
            .snapshot_after(|s| {
                s.contains(" Help ") && (s.contains("esc close") || s.contains("small"))
            })
            .unwrap();
        assert_eq!(screen.contains("to filter by key"), fits, "{screen}");
        assert_eq!(screen.contains("terminal too small"), !fits, "{screen}");
        quit_from_help(t);
    }
}

// Where few keys act and all of them fit, the popup is no taller than they
// are.
#[test]
fn a_help_popup_that_fits_ends_under_its_last_key() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let mut t = postal(&home, (120, 50));
    t.wait_until(loaded).unwrap();
    t.send(Key::Char(',')).unwrap();
    t.wait_until(|s| s.contains(" Settings ")).unwrap();
    t.send(Key::Char('?')).unwrap();
    let screen = t.snapshot_after(popup_open).unwrap();
    let footer = (0..screen.rows())
        .find(|&row| screen.row_text(row).contains("/ filter · j/k scroll"))
        .unwrap();
    let last = screen.row_text(footer - 2);
    assert!(last.contains("  "), "{screen}");
    let left = screen.row_text(footer).find("/ filter").unwrap();
    let last: String = last.chars().skip(left - 4).take(40).collect();
    assert!(last.contains(char::is_alphabetic), "{screen}");
    quit_from_help(t);
}

// Local Drafts has so few keys that the popup's own are the widest row.
#[test]
fn a_help_popup_of_few_keys_is_as_wide_as_its_own() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let mut t = postal(&home, (120, 50));
    t.wait_until(loaded).unwrap();
    show(&mut t, "local");
    t.wait_until(|s| s.contains(" Local Drafts ")).unwrap();
    t.send(Key::Char('?')).unwrap();
    t.wait_until(popup_open).unwrap();
    t.send(Key::Char('/')).unwrap();
    t.wait_until(|s| s.contains("enter keep · ↑/↓ scroll · esc clear"))
        .unwrap();
    t.send(Key::Esc).unwrap();
    quit_from_help(t);
}
