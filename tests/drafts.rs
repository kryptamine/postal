//! The editor's plain exit keeps a Draft, as `d` in its preview does, and
//! Local Drafts in the Folder Picker
//! lists every Draft and Outbox Message to take up again; a Reply to a
//! Message already answered by a Draft opens that Draft.

use crate::support;

use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf};

use support::{
    editor::{saved, sending},
    escape,
    fake_imap::{FakeImap, FakeMessage},
    fake_smtp::FakeSmtp,
    home::Home,
    picker::picked,
    quit,
};
use termlens::{Color, Key, Screen, Terminal};

const WRITTEN: &str = "To: Bob Example <bob@example.com>\nSubject: Café plans\n\nHi Bob\n";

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
    let home = Home::for_servers(&imap, &smtp);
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
    let home = Home::for_servers(&imap, &smtp);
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
    let home = Home::for_servers(&imap, &smtp);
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
    let home = Home::for_servers(&imap, &smtp);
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
    // Every row of what went wrong reads as an error, and no field does.
    let red = |row| {
        let cell = screen.cell(row, 2).unwrap();
        cell.style().fg == Color::Indexed(1)
    };
    let field = (0..screen.rows())
        .find(|&row| screen.row_text(row).contains("From    "))
        .unwrap();
    // The blank row between them is drawn in no style.
    assert!((1..field - 1).all(red), "{screen}");
    assert!(!red(field), "{screen}");

    // Read-only: no key sends, edits or discards it, and Ctrl-Q is no `q`.
    t.send(Key::Ctrl('q')).unwrap();
    for key in ['y', 'e', 'd'] {
        t.send(Key::Char(key)).unwrap();
    }

    // Still the Outbox Message: the help lists its keys.
    t.send(Key::Char('?')).unwrap();
    t.wait_until(|s| s.contains("back to Local Drafts"))
        .unwrap();
    escape(&mut t, |s| s.contains(" Outbox ") && s.contains("Hi Bob"));

    t.send(Key::Char('q')).unwrap();
    t.wait_until(|s| local(s) && !s.contains("Hi Bob")).unwrap();
    // Ctrl-C quits from the Outbox Message as from anywhere.
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains(" Outbox ") && s.contains("Hi Bob"))
        .unwrap();
    quit(t);
    assert_eq!(drafts(&home), Vec::<PathBuf>::new());
    assert!(smtp.received().is_empty());
}

#[test]
fn backspace_discards_a_draft_in_local_drafts_and_u_brings_it_back() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = Home::for_servers(&imap, &smtp);
    let mut t = kept(&home);
    let before = drafts(&home);
    open_local(&mut t);
    t.wait_until(|s| s.contains("Café plans")).unwrap();

    // The list reads the disk again at once, not on its next timed look.
    t.send(Key::Backspace).unwrap();
    let screen = t
        .snapshot_after(|s| s.contains("Discarded · u undo"))
        .unwrap();
    assert!(screen.contains("no Drafts"), "{screen}");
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
    let home = Home::for_servers(&imap, &smtp);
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
    let home = Home::for_servers(&imap, &smtp);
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
    let home = Home::for_servers(&imap, &smtp);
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

/// Four Drafts written straight to disk, `Draft 4` the newest; the second
/// newest attaches a file.
fn four_drafts(home: &Home) {
    fs::create_dir_all(home.drafts_dir()).unwrap();
    for n in 1..=4 {
        let attach = if n == 3 {
            "Attach: /tmp/report.pdf\n"
        } else {
            ""
        };
        let text = format!("To: bob{n}@example.com\nSubject: Draft {n}\n{attach}\nHi\n");
        fs::write(home.drafts_dir().join(format!("{n}.eml")), text).unwrap();
    }
}

/// Whether the cell at `row`, `col` is drawn reversed, as the selected row is.
fn reversed(screen: &Screen, row: u16, col: u16) -> bool {
    screen.cell(row, col).unwrap().style().reverse
}

// Three rows fit: moving past them scrolls the selected row into sight, and
// the highlight stops short of the border.
#[test]
fn j_and_k_move_through_local_drafts_which_scroll_to_the_selected() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = Home::for_servers(&imap, &smtp);
    four_drafts(&home);
    let mut t = home
        .terminal()
        .size(60, 6)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Ada Lovelace")).unwrap();
    open_local(&mut t);
    let screen = t.snapshot_after(|s| s.contains("Draft 4")).unwrap();
    assert_eq!(
        screen.row_text(1),
        "│ Draft   bob4@example.com   Draft 4                       │"
    );
    assert_eq!(
        screen.row_text(2),
        "│ Draft   bob3@example.com   Draft 3                 + 1   │"
    );
    assert!(
        reversed(&screen, 1, 1) && !reversed(&screen, 1, 0),
        "{screen}"
    );
    assert!(!reversed(&screen, 2, 1), "{screen}");

    for key in [Key::Char('j'), Key::Down, Key::Char('j')] {
        t.send(key).unwrap();
    }

    let screen = t
        .snapshot_after(|s| s.row_text(3).contains("Draft 1"))
        .unwrap();
    assert!(screen.row_text(1).contains("Draft 3"), "{screen}");
    assert!(
        reversed(&screen, 3, 1) && !reversed(&screen, 1, 1),
        "{screen}"
    );

    t.send(Key::Char('k')).unwrap();
    t.send(Key::Up).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| previewed(s) && s.contains("report.pdf"))
        .unwrap();
    t.send(Key::Char('q')).unwrap();
    t.wait_until(|s| local(s) && !previewed(s)).unwrap();
    t.send(Key::Char('q')).unwrap();
    t.wait_until(|s| !local(s) && s.contains("Ada Lovelace"))
        .unwrap();
    quit(t);
}

// Narrower than a row's kind, the pane cuts every cell at its padding:
// neither the kind nor the count of files attached runs over the border.
#[test]
fn local_drafts_too_narrow_cut_their_cells_at_the_border() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = Home::for_servers(&imap, &smtp);
    four_drafts(&home);
    let mut t = home
        .terminal()
        .size(8, 8)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("termin")).unwrap();
    t.send(Key::Char('f')).unwrap();
    t.send_str("local").unwrap();
    t.wait_until(|s| s.contains("L…")).unwrap();
    t.send(Key::Enter).unwrap();
    let screen = t
        .snapshot_after(|s| s.row_text(0).starts_with("┌ Loc"))
        .unwrap();
    assert_eq!(screen.row_text(1), "│ Dra… │", "{screen}");
    assert_eq!(screen.row_text(2), "│ Dra… │", "{screen}");
    quit(t);
}

// A directory Postal cannot read is no empty list: Local Drafts says it
// could not list, for the Drafts and the Outbox alike.
#[test]
fn local_drafts_that_cannot_be_read_say_so() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = Home::for_servers(&imap, &smtp);
    for dir in [home.drafts_dir(), home.outbox_dir()] {
        fs::create_dir_all(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o000)).unwrap();
        let mut t = postal(&home);
        t.wait_until(listed).unwrap();
        t.send(Key::Char('f')).unwrap();
        t.send_str("local").unwrap();
        t.wait_until(|s| picked(s).first().is_some_and(|f| f == "Local Drafts"))
            .unwrap();
        t.send(Key::Enter).unwrap();
        let said = t.wait_until(|s| s.contains("could not list Local Drafts"));
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        said.unwrap();
        quit(t);
    }
}

// The notes go first: notes that cannot be removed keep the Draft whole.
#[test]
fn a_draft_whose_notes_cannot_be_removed_is_not_discarded() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = Home::for_servers(&imap, &smtp);
    let mut t = kept(&home);
    open_local(&mut t);
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| previewed(s) && s.contains("Hi Bob"))
        .unwrap();
    let draft = drafts(&home).pop().unwrap();
    fs::create_dir(draft.with_extension("json")).unwrap();

    t.send(Key::Char('d')).unwrap();
    t.wait_until(|s| s.contains("could not discard the Draft") && previewed(s))
        .unwrap();
    quit(t);
    assert_eq!(drafts(&home), vec![draft]);
}

// A Reply to another Message of the same Account is a Draft of its own.
#[test]
fn a_reply_to_another_message_writes_a_draft_of_its_own() {
    let imap = FakeImap::start(vec![
        FakeMessage {
            from_address: "ada@example.com",
            ..FakeMessage::new("Ada Lovelace", "Weekly notes", "2024-11-18T09:00:00Z")
        }
        .header("Message-ID", "<notes@example.com>"),
        FakeMessage {
            from_address: "bob@example.com",
            ..FakeMessage::new("Bob Example", "Lunch", "2024-11-19T09:00:00Z")
        }
        .header("Message-ID", "<lunch@example.com>"),
    ]);
    let smtp = FakeSmtp::start();
    let home = Home::for_servers(&imap, &smtp);
    let mut t = postal(&home);
    t.wait_until(|s| listed(s) && s.contains("Lunch")).unwrap();
    t.send(Key::Char('r')).unwrap();
    t.wait_until(saved).unwrap();
    // The toast gone, the next one tells the second editor has returned.
    t.wait_until(|s| !saved(s)).unwrap();
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| s.contains("Subject Weekly notes"))
        .unwrap();
    t.send(Key::Char('r')).unwrap();
    t.wait_until(saved).unwrap();
    assert_eq!(drafts(&home).len(), 2);
    quit(t);
}

// A Draft's long line wraps inside the pane's padding, and `?` opens the
// help on the preview's keys.
#[test]
fn a_draft_preview_wraps_inside_its_padding_and_has_help() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = Home::for_servers(&imap, &smtp);
    fs::create_dir_all(home.drafts_dir()).unwrap();
    let long = format!("{} {}", "word ".repeat(10), "x".repeat(60));
    let text = format!("To: bob@example.com\nSubject: Long\n\n{long}\n");
    fs::write(home.drafts_dir().join("1.eml"), text).unwrap();
    let mut t = home
        .terminal()
        .size(40, 20)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Ada Lovelace")).unwrap();
    open_local(&mut t);
    t.send(Key::Enter).unwrap();
    let screen = t
        .snapshot_after(|s| s.contains(" Draft ") && s.contains("word"))
        .unwrap();
    insta::assert_snapshot!(screen);

    t.send(Key::Char('?')).unwrap();
    t.wait_until(|s| s.contains("send the Draft")).unwrap();
    escape(&mut t, |s| !s.contains("send the Draft"));
    quit(t);
}

// `postal <mailto>` writes a Draft beside the TUI: the rows move, and the
// selection stays on its Draft.
#[test]
fn a_draft_written_beside_the_tui_keeps_the_selection() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = Home::for_servers(&imap, &smtp);
    four_drafts(&home);
    let mut t = postal(&home);
    t.wait_until(listed).unwrap();
    open_local(&mut t);
    t.wait_until(|s| s.row_text(1).contains("Draft 4")).unwrap();
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| reversed(s, 2, 1)).unwrap();
    let text = "To: bob5@example.com\nSubject: Draft 5\n\nHi\n";
    fs::write(home.drafts_dir().join("5.eml"), text).unwrap();
    let screen = t
        .snapshot_after(|s| s.row_text(1).contains("Draft 5"))
        .unwrap();
    assert!(screen.row_text(3).contains("Draft 3"), "{screen}");
    assert!(
        reversed(&screen, 3, 1) && !reversed(&screen, 2, 1),
        "{screen}"
    );
    quit(t);
}
