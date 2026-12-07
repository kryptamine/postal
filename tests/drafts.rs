//! The editor's plain exit keeps a Draft, as `d` in its preview does, and
//! Local Drafts in the Folder Picker
//! lists every Draft and Outbox Message to take up again; a Reply to a
//! Message already answered by a Draft opens that Draft.

use crate::support;

use std::{fs, path::PathBuf};

use support::{
    editor::{saved, sending},
    fake_imap::{EMAIL, FakeImap, FakeMessage},
    fake_oauth,
    fake_smtp::FakeSmtp,
    home::Home,
    picker::picked,
    quit,
};
use termlens::{Key, Screen, Terminal};

const WRITTEN: &str = "To: Bob Example <bob@example.com>\nSubject: Café plans\n\nHi Bob\n";

fn home(imap: &FakeImap, smtp: &FakeSmtp) -> Home {
    Home::new(&format!(
        "email = \"{EMAIL}\"\n\n[imap]\nhost = \"127.0.0.1\"\nport = {}\ntls = false\n\n[smtp]\nhost = \"127.0.0.1\"\nport = {}\ntls = false\n\n[secrets]\nstore = \"file\"\n{}",
        imap.port,
        smtp.port,
        fake_oauth::shared().config()
    ))
}

/// `$EDITOR` copies `WRITTEN` over the Draft, as if the user wrote it.
fn postal(home: &Home) -> Terminal {
    launch(home, str::to_owned)
}

/// [`postal`] with an editor that ends in the Draft's Send.
fn sending_postal(home: &Home) -> Terminal {
    launch(home, sending)
}

fn launch(home: &Home, editor: impl Fn(&str) -> String) -> Terminal {
    let next = home.xdg_config_home().join("next");
    fs::write(&next, WRITTEN).unwrap();
    home.terminal()
        .size(100, 30)
        .env("EDITOR", editor(&format!("cp '{}'", next.display())))
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

fn inbox() -> FakeImap {
    FakeImap::start(vec![
        FakeMessage {
            from_address: "ada@example.com",
            ..FakeMessage::new("Ada Lovelace", "Weekly notes", "2024-11-18T09:00:00Z")
        }
        .header("Message-ID", "<notes@example.com>"),
    ])
}

fn listed(screen: &Screen) -> bool {
    screen.contains("Weekly notes") && !screen.contains(" Draft ") && !local(screen)
}

fn previewed(screen: &Screen) -> bool {
    screen.contains(" Draft ") && screen.contains("y send")
}

fn local(screen: &Screen) -> bool {
    screen.contains(" Local Drafts ")
}

/// Started on the Message List, a Draft written with `c` and kept by the
/// editor's plain exit.
fn kept(home: &Home) -> Terminal {
    let mut t = postal(home);
    t.wait_until(listed).unwrap();
    t.send(Key::Char('c')).unwrap();
    t.wait_until(|s| saved(s) && listed(s)).unwrap();
    t
}

fn open_local(t: &mut Terminal) {
    t.send(Key::Char('f')).unwrap();
    t.send_str("local").unwrap();
    t.wait_until(|s| picked(s).first().is_some_and(|f| f == "Local Drafts"))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(local).unwrap();
}

/// The Drafts' files, notes left out.
fn drafts(home: &Home) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(home.drafts_dir()) else {
        return Vec::new();
    };

    entries
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "eml"))
        .collect()
}

#[test]
fn a_kept_draft_shows_in_local_drafts_after_a_restart_and_sends_from_there() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = home(&imap, &smtp);
    quit(kept(&home));
    assert_eq!(drafts(&home).len(), 1);

    let mut t = postal(&home);
    t.wait_until(listed).unwrap();
    open_local(&mut t);
    t.wait_until(|s| s.contains("bob@example.com") && s.contains("Café plans"))
        .unwrap();

    t.send(Key::Enter).unwrap();
    t.wait_until(|s| previewed(s) && s.contains("Hi Bob"))
        .unwrap();
    t.send(Key::Char('y')).unwrap();
    // Sent, the Draft leaves the list it was opened from.
    t.wait_until(|s| s.contains("Sent") && local(s) && !s.contains("Café plans"))
        .unwrap();
    quit(t);
    assert_eq!(smtp.received().len(), 1);
}

#[test]
fn a_second_reply_to_the_same_message_opens_the_first_draft() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = home(&imap, &smtp);
    let mut t = postal(&home);
    t.wait_until(listed).unwrap();
    t.send(Key::Char('r')).unwrap();
    t.wait_until(|s| saved(s) && listed(s)).unwrap();
    quit(t);
    let first = drafts(&home);
    assert_eq!(first.len(), 1);

    // After a restart too, and for Reply All as for Reply.
    let mut t = postal(&home);
    t.wait_until(listed).unwrap();
    t.send(Key::Char('R')).unwrap();
    t.wait_until(|s| saved(s) && listed(s)).unwrap();
    quit(t);
    assert_eq!(drafts(&home), first);
}

#[test]
fn a_cache_schema_change_leaves_the_drafts_in_place() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = home(&imap, &smtp);
    quit(kept(&home));
    let before = drafts(&home);

    fs::remove_file(home.cache_path()).unwrap();
    let old = rusqlite::Connection::open(home.cache_path()).unwrap();
    old.execute_batch("CREATE TABLE rows (x); PRAGMA user_version = 0;")
        .unwrap();
    drop(old);

    let mut t = postal(&home);
    t.wait_until(|s| s.contains("cache rebuilt")).unwrap();
    t.wait_until(listed).unwrap();
    open_local(&mut t);
    t.wait_until(|s| s.contains("Café plans")).unwrap();
    quit(t);
    assert_eq!(drafts(&home), before);
}

#[test]
fn an_outbox_message_shows_read_only_with_its_last_error() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    smtp.down();
    let home = home(&imap, &smtp);
    let mut t = sending_postal(&home);
    t.wait_until(listed).unwrap();
    t.send(Key::Char('c')).unwrap();
    t.wait_until(|s| listed(s) && s.contains("1 outbox"))
        .unwrap();

    open_local(&mut t);
    t.wait_until(|s| s.contains("Outbox") && s.contains("Café plans"))
        .unwrap();
    t.send(Key::Enter).unwrap();
    let screen = t
        .snapshot_after(|s| s.contains(" Outbox ") && s.contains("Hi Bob"))
        .unwrap();
    assert!(screen.contains("SMTP: "), "{screen}");
    assert!(!screen.contains("y send"), "{screen}");

    // Read-only: no key sends, edits or discards it.
    for key in ['y', 'e', 'd'] {
        t.send(Key::Char(key)).unwrap();
    }

    t.send(Key::Char('q')).unwrap();
    t.wait_until(|s| local(s) && !s.contains("Hi Bob")).unwrap();
    quit(t);
    assert_eq!(drafts(&home), Vec::<PathBuf>::new());
    assert!(smtp.received().is_empty());
}

#[test]
fn backspace_discards_a_draft_in_local_drafts_and_u_brings_it_back() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = home(&imap, &smtp);
    let mut t = kept(&home);
    let before = drafts(&home);
    open_local(&mut t);
    t.wait_until(|s| s.contains("Café plans")).unwrap();

    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| s.contains("Discarded · u undo") && s.contains("no Drafts"))
        .unwrap();
    assert_eq!(drafts(&home), Vec::<PathBuf>::new());

    t.send(Key::Char('u')).unwrap();
    // The toast says the Draft is back, not that it is gone.
    t.wait_until(|s| {
        previewed(s)
            && s.contains("Café plans")
            && s.contains("restored")
            && !s.contains("Discarded")
    })
    .unwrap();
    assert_eq!(drafts(&home), before);
    t.send(Key::Char('q')).unwrap();
    t.wait_until(|s| local(s) && s.contains("Café plans") && !previewed(s))
        .unwrap();
    quit(t);
}

// Back is `q` or Esc everywhere else, so neither may discard a Draft.
#[test]
fn q_and_esc_close_a_draft_opened_from_local_drafts_and_keep_it() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = home(&imap, &smtp);
    let mut t = kept(&home);
    let before = drafts(&home);
    open_local(&mut t);

    for back in [Key::Char('q'), Key::Esc] {
        t.send(Key::Enter).unwrap();
        t.wait_until(|s| previewed(s) && s.contains("Hi Bob"))
            .unwrap();
        t.send(back).unwrap();
        t.wait_until(|s| local(s) && s.contains("Café plans") && !previewed(s))
            .unwrap();
        assert_eq!(drafts(&home), before);
    }

    quit(t);
}

// A Draft its editor removed cannot be read back: no preview of what it
// was stays, and its Send sends nothing.
#[test]
fn a_draft_its_editor_removed_closes_and_sends_nothing() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = home(&imap, &smtp);
    quit(kept(&home));

    let mut t = launch(&home, |_| sending("rm"));
    t.wait_until(listed).unwrap();
    open_local(&mut t);
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| previewed(s) && s.contains("Hi Bob"))
        .unwrap();
    t.send(Key::Char('e')).unwrap();
    t.wait_until(|s| s.contains("could not read the Draft") && !previewed(s))
        .unwrap();
    quit(t);
    assert!(smtp.received().is_empty());
}

// A title wider than its pane is cut short of the corner, which stays.
#[test]
fn a_pane_title_too_wide_keeps_its_corner() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = home(&imap, &smtp);
    let mut t = home
        .terminal()
        .size(15, 20)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("too sm")).unwrap();
    t.send(Key::Char('f')).unwrap();
    t.send_str("local").unwrap();
    t.wait_until(|s| picked(s).first().is_some_and(|f| f.starts_with("Local Dr")))
        .unwrap();
    t.send(Key::Enter).unwrap();
    let screen = t
        .snapshot_after(|s| s.row_text(0).starts_with("┌ Local"))
        .unwrap();
    assert_eq!(screen.row_text(0), "┌ Local Drafts┐", "{screen}");
    quit(t);
}
