//! Nerd Font icons: `icons = "auto"` draws them only in a terminal that
//! bundles the symbols, `nerd` always, `none` never.

use crate::support;

use std::fs;

use support::{
    editor::sending,
    fake_imap::{EMAIL, FakeImap, FakeMessage, Outage, Stall},
    fake_oauth,
    fake_smtp::FakeSmtp,
    home::Home,
    picker::picked,
    quit,
};
use termlens::{Key, Screen, Terminal};

const OUTBOX: &str = "\u{f048a}";
const OFFLINE: &str = "\u{f0319}";
const ANSWERED: &str = "\u{f045a}";
const SPINNER: [char; 8] = ['⣾', '⣽', '⣻', '⢿', '⡿', '⣟', '⣯', '⣷'];

fn home(icons: &str, imap: &FakeImap, smtp: &FakeSmtp) -> Home {
    Home::new(&format!(
        "email = \"{EMAIL}\"\n{icons}\n[imap]\nhost = \"127.0.0.1\"\nport = {}\ntls = false\n\n[smtp]\nhost = \"127.0.0.1\"\nport = {}\ntls = false\n\n[secrets]\nstore = \"file\"\n{}",
        imap.port,
        smtp.port,
        fake_oauth::shared().config()
    ))
}

/// Run under `terminal` as `TERM_PROGRAM`, or none; `$EDITOR` writes a
/// Draft to Bob and sends it.
fn postal(home: &Home, terminal: Option<&str>) -> Terminal {
    let next = home.xdg_config_home().join("next");
    fs::write(&next, "To: bob@example.com\nSubject: Plans\n\nHi Bob\n").unwrap();
    let builder = home
        .terminal()
        .size(100, 30)
        .env("EDITOR", sending(&format!("cp '{}'", next.display())));
    let builder = match terminal {
        Some(terminal) => builder.env("TERM_PROGRAM", terminal),
        None => builder,
    };

    builder.spawn(env!("CARGO_BIN_EXE_postal")).unwrap()
}

fn inbox() -> FakeImap {
    let server = FakeImap::start(vec![
        FakeMessage::new("Cy", "Old plans", "2024-11-17T09:00:00Z").answered(),
        FakeMessage::new("Ada", "Weekly notes", "2024-11-18T09:00:00Z").unread(),
    ]);
    server.add_folder("[Gmail]/Trash", &["\\Trash"], vec![]);
    server.add_folder("Work", &[], vec![]);
    server
}

/// The Folder Picker's rows, once every Folder is listed and counted.
fn picker_rows(t: &mut Terminal) -> (Vec<String>, Screen) {
    t.send(Key::Char('f')).unwrap();
    let counted = |s: &Screen, name: &str| picked(s).iter().any(|row| row.ends_with(name));
    let screen = t
        .snapshot_after(|s| counted(s, "Work 0") && counted(s, "Trash 0"))
        .unwrap();
    (picked(&screen), screen)
}

#[test]
fn auto_draws_icons_in_a_terminal_that_bundles_them() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = home("", &imap, &smtp);
    let mut t = postal(&home, Some("ghostty"));
    let screen = t.snapshot_after(|s| s.contains("Weekly notes")).unwrap();
    // The Unread mark is a dot in either look, level with an avatar's letters.
    assert!(
        screen.contains(ANSWERED) && screen.contains("●"),
        "{screen}"
    );

    let (rows, screen) = picker_rows(&mut t);
    assert_eq!(
        rows,
        [
            "\u{f0687} Inbox 1 / 2",
            "\u{f0322} Local Drafts",
            "\u{f01b4} Trash 0",
            "\u{f024b} Work 0",
        ],
        "{screen}"
    );
    quit(t);
}

// Without a known terminal nothing tells whether the font has the glyphs,
// and a missing glyph draws as a box.
#[test]
fn auto_keeps_the_plain_look_elsewhere_and_none_keeps_it_everywhere() {
    for (icons, terminal) in [
        ("", Some("iTerm.app")),
        ("icons = \"none\"", Some("ghostty")),
    ] {
        let (imap, smtp) = (inbox(), FakeSmtp::start());
        let home = home(icons, &imap, &smtp);
        let mut t = postal(&home, terminal);
        let screen = t.snapshot_after(|s| s.contains("Weekly notes")).unwrap();
        assert!(!screen.contains(ANSWERED), "{screen}");

        let (rows, screen) = picker_rows(&mut t);
        assert_eq!(
            rows,
            ["Inbox 1 / 2", "Local Drafts", "Trash 0", "Work 0"],
            "{screen}"
        );
        quit(t);
    }
}

#[test]
fn nerd_marks_an_outbox_message_and_an_outage() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    smtp.down();
    let home = home("icons = \"nerd\"", &imap, &smtp);
    let mut t = postal(&home, None);
    t.wait_until(|s| s.contains("Weekly notes")).unwrap();
    t.send(Key::Char('c')).unwrap();
    t.wait_until(|s| s.contains("1 outbox")).unwrap();

    t.send(Key::Char('f')).unwrap();
    t.send_str("local").unwrap();
    t.wait_until(|s| {
        picked(s)
            .first()
            .is_some_and(|f| f.ends_with("Local Drafts"))
    })
    .unwrap();
    t.send(Key::Enter).unwrap();
    let screen = t
        .snapshot_after(|s| s.contains(" Local Drafts ") && s.contains(OUTBOX))
        .unwrap();
    assert!(!screen.contains("Outbox "), "{screen}");
    quit(t);

    imap.fail(Outage::Offline);
    let mut t = postal(&home, None);
    t.wait_until(|s| {
        let hint = s.row_text(s.rows() - 1);
        hint.contains(&format!("{OFFLINE} offline · retry in"))
    })
    .unwrap();
    quit(t);
}

// A sync waiting on the server still moves on screen, step by step: an icon
// redrawn only by the sync's own news, about a second apart, skips steps.
#[test]
fn nerd_turns_the_icon_of_a_sync_under_way() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    imap.stall(Stall::Fetch);
    let home = home("icons = \"nerd\"", &imap, &smtp);
    let mut t = postal(&home, None);
    let turning = |s: &Screen| {
        let hint = s.row_text(s.rows() - 1);
        hint.contains("syncing")
            .then(|| {
                hint.chars()
                    .find_map(|c| SPINNER.iter().position(|&g| g == c))
            })
            .flatten()
    };
    let (mut last, mut steps) = (None, 0);
    t.wait_until(|s| {
        let glyph = turning(s);
        if glyph != last {
            let next = last.map(|at| (at + 1) % SPINNER.len());
            steps = if glyph.is_some() && glyph == next {
                steps + 1
            } else {
                0
            };
            last = glyph;
        }

        steps >= 3
    })
    .unwrap();
    imap.release();
    quit(t);
}

/// The senders whose card carries the `\\Answered` mark.
fn answered(screen: &Screen) -> Vec<String> {
    (0..screen.rows())
        .map(|row| screen.row_text(row))
        .filter(|text| text.contains(ANSWERED))
        .filter_map(|text| {
            Some(
                text.split(ANSWERED)
                    .nth(1)?
                    .split_whitespace()
                    .next()?
                    .to_owned(),
            )
        })
        .collect()
}

// A Reply sent from Postal marks its Thread too, not only one answered elsewhere.
#[test]
fn nerd_marks_a_thread_answered_on_the_server_or_by_a_sent_reply() {
    let imap = FakeImap::start(vec![
        FakeMessage::new("Cy", "Old plans", "2024-11-17T09:00:00Z").answered(),
        FakeMessage::new("Bob", "Lunch", "2024-11-18T09:00:00Z"),
    ]);
    let smtp = FakeSmtp::start();
    let home = home("icons = \"nerd\"", &imap, &smtp);
    let mut t = postal(&home, None);
    let screen = t
        .snapshot_after(|s| s.contains("Lunch") && s.contains("Old plans"))
        .unwrap();
    assert_eq!(answered(&screen), ["Cy"], "{screen}");

    t.send(Key::Char('r')).unwrap();
    let screen = t
        .snapshot_after(|s| s.contains("Sent") && answered(s).len() == 2)
        .unwrap();
    assert_eq!(answered(&screen), ["Bob", "Cy"], "{screen}");
    quit(t);
}

// A Thread answered in another Folder is answered too.
#[test]
fn nerd_marks_a_thread_answered_in_another_folder() {
    let imap = FakeImap::start(vec![
        FakeMessage::new("Cy", "Old plans", "2024-11-18T09:00:00Z").in_thread(0),
        FakeMessage::new("Bob", "Lunch", "2024-11-17T09:00:00Z"),
    ]);
    let filed = FakeMessage::new("Cy", "Plans", "2024-11-16T09:00:00Z")
        .in_thread(0)
        .answered();
    imap.add_folder("Archive", &[], vec![filed]);
    imap.add_all_mail("[Gmail]/All Mail");
    let smtp = FakeSmtp::start();
    let home = home("icons = \"nerd\"", &imap, &smtp);
    let mut t = postal(&home, None);
    let screen = t
        .snapshot_after(|s| s.contains("Lunch") && s.contains("Old plans"))
        .unwrap();
    assert!(answered(&screen).is_empty(), "{screen}");
    // Reading the Thread brings its Message in Archive through All Mail.
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.row_text(0).contains(" 2/2 ")).unwrap();
    t.send(Key::Char('q')).unwrap();
    t.wait_until(|s| answered(s) == ["Cy"]).unwrap();
    quit(t);
}
