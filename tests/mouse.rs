//! The mouse: when Postal has it and gives it back.

use crate::support;

use std::fs;

use support::{
    browser::Browser,
    escape,
    fake_body::FakeBody,
    fake_imap::{FakeImap, FakeMessage},
    home::Home,
    quit, wait_for,
};
use termlens::{Key, MouseMode, Screen, Terminal};

fn spawn(home: &Home, browser: &Browser) -> Terminal {
    let mut t = home
        .terminal()
        .size(120, 30)
        .env("PATH", browser.path())
        .env(
            "PAGER",
            "cat > /dev/null; printf 'pager done'; read answer < /dev/tty",
        )
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains(" Inbox ")).unwrap();
    t
}

/// Sixty numbered lines, more than any pane here holds.
fn long_body() -> FakeBody {
    let lines: Vec<String> = (1..=60).map(|n| format!("Line {n:02}")).collect();
    FakeBody::plain(&lines.join("\r\n"))
}

fn start(messages: Vec<FakeMessage>) -> (FakeImap, Home, Browser) {
    let server = FakeImap::start(messages);
    let home = Home::for_server(&server);
    (server, home, Browser::new())
}

fn long_mail() -> Vec<FakeMessage> {
    vec![
        FakeMessage::new("Ada", "Older", "2024-11-17T09:00:00Z")
            .body(FakeBody::plain("Older body")),
        FakeMessage::new("Bob", "Newer", "2024-11-18T09:00:00Z").body(long_body()),
    ]
}

fn config(home: &Home) -> String {
    fs::read_to_string(home.config_path()).unwrap()
}

/// Presses, drags and the wheel, but never plain movement, which would draw
/// a frame for each cell the pointer crosses.
fn captured(screen: &Screen) -> bool {
    let modes = screen.mouse_modes();
    modes.contains(MouseMode::ButtonMotion) && !modes.contains(MouseMode::AnyMotion)
}

fn released(screen: &Screen) -> bool {
    screen.mouse_modes().is_empty()
}

// A program in the foreground and the shell after Postal get a terminal
// that reports no mouse: they would read a report as typed text.
#[test]
fn the_mouse_goes_with_the_terminal() {
    let (_server, home, browser) = start(long_mail());
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| s.contains("│ Line 01") && captured(s))
        .unwrap();

    t.send(Key::Char('|')).unwrap();
    t.wait_until(|s| s.contains("pager done") && released(s))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains(" Inbox ") && captured(s))
        .unwrap();

    t.send(Key::Char('q')).unwrap();
    assert!(t.wait_exit().unwrap().success());
    assert!(released(&t.screen()));
}

// Onboarding keeps the terminal's own paste and selection.
#[test]
fn onboarding_leaves_the_mouse_to_the_terminal() {
    let (_server, home, browser) = start(long_mail());
    let mut t = spawn(&home, &browser);
    t.wait_until(captured).unwrap();
    t.send(Key::Char(',')).unwrap();
    t.wait_until(|s| s.contains("+ Add account")).unwrap();
    t.send(Key::Down).unwrap();
    t.send(Key::Down).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("iCloud") && released(s))
        .unwrap();
    escape(&mut t, |s| s.contains(" Inbox ") && captured(s));
    quit(t);
}

#[test]
fn settings_gives_the_mouse_back_at_once() {
    let (_server, home, browser) = start(long_mail());
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| s.contains("│ Line 01") && captured(s))
        .unwrap();
    t.send(Key::Char(',')).unwrap();
    t.wait_until(|s| s.contains(" Settings ")).unwrap();
    for _ in 0..6 {
        t.send(Key::Tab).unwrap();
    }

    t.wait_until(|s| s.contains("Postal takes the mouse"))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(released).unwrap();
    wait_for(|| config(&home).contains("mouse = false"));
    escape(&mut t, |s| !s.contains(" Settings "));
    // The pager hands the terminal back as it was taken.
    t.send(Key::Char('|')).unwrap();
    t.wait_until(|s| s.contains("pager done")).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains(" Inbox ") && released(s))
        .unwrap();
    quit(t);

    let mut t = spawn(&home, &browser);
    t.wait_until(|s| s.contains("│ Line 01") && released(s))
        .unwrap();
    t.send(Key::Char(',')).unwrap();
    t.wait_until(|s| s.contains(" Settings ")).unwrap();
    for _ in 0..6 {
        t.send(Key::Tab).unwrap();
    }

    t.send(Key::Enter).unwrap();
    t.wait_until(captured).unwrap();
    // On is the default, which the file does not repeat.
    wait_for(|| !config(&home).contains("mouse"));
    quit(t);
}
