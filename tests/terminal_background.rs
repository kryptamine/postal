//! Postal asks the terminal for its background colour as it starts.

use std::{thread, time::Duration};

use crate::support;

use support::{
    fake_body::FakeBody,
    fake_imap::{FakeImap, FakeMessage},
    home::Home,
    quit,
};
use termlens::{Key, Screen};

// Read as keys, the `/` of an answer over a slow connection opens a Search,
// which takes the `?`.
#[test]
fn a_slow_answer_is_not_taken_for_keys() {
    let server = FakeImap::start(vec![
        FakeMessage::new("Ada", "Weekly notes", "2024-11-18T09:00:00Z")
            .body(FakeBody::plain("See you soon.")),
    ]);
    let home = Home::for_server(&server);
    let mut t = home
        .terminal()
        .answer_queries(false)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(Screen::alternate_screen).unwrap();
    thread::sleep(Duration::from_millis(300));
    t.send_str("\x1b]11;rgb:0000/0000/0000\x1b\\\x1b[?62;c")
        .unwrap();
    t.wait_until(|s| s.contains("Weekly notes")).unwrap();
    t.send(Key::Char('?')).unwrap();
    t.wait_until(|s| s.contains("┌ Help ")).unwrap();
    t.send(Key::Char('?')).unwrap();
    t.wait_until(|s| !s.contains("┌ Help ")).unwrap();
    quit(t);
}
