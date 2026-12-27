//! The editor's Send, as `:PostalSend` ends it, moves a Draft to the
//! Outbox, which the sync connection sends: a
//! Message waits there while the fake SMTP server is down, goes back to the
//! Drafts when refused, and is never sent twice once accepted. A Send is
//! held for `send-delay` first, and `u` takes it back inside that window.

use crate::support;

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    time::Duration,
};

use mail_parser::MessageParser;
use support::{
    editor::SendingEditor,
    fake_imap::{FakeImap, FakeMessage, Refusal, Stall},
    fake_smtp::FakeSmtp,
    home::Home,
    quit, wait_for,
};
use termlens::{Key, Screen, Terminal};

const WRITTEN: &str = "To: Bob Example <bob@example.com>\nSubject: Plans\n\nHi Bob\n";

const REFUSAL: &str = "554 5.7.1 Message rejected by policy";

fn postal(home: &Home, editor: &SendingEditor) -> Terminal {
    holding(home, editor, "0")
}

/// Postal with its Sends held for `delay` seconds.
fn holding(home: &Home, editor: &SendingEditor, delay: &str) -> Terminal {
    home.terminal()
        .size(100, 30)
        .env("EDITOR", editor.command())
        .env("POSTAL_SEND_DELAY", delay)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

/// Postal waking from sleep every `secs` seconds of a connection.
fn waking(home: &Home, editor: &SendingEditor, secs: &str) -> Terminal {
    home.terminal()
        .size(100, 30)
        .env("EDITOR", editor.command())
        .env("POSTAL_SEND_DELAY", "0")
        .env("POSTAL_WAKE", secs)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

fn inbox() -> FakeImap {
    FakeImap::start(vec![FakeMessage::new(
        "Ada Lovelace",
        "Weekly notes",
        "2024-11-18T09:00:00Z",
    )])
}

fn listed(screen: &Screen) -> bool {
    screen.contains("Weekly notes") && !screen.contains(" Draft ")
}

/// Started on the Message List, a Draft written and sent from the editor.
fn sent(home: &Home, editor: &SendingEditor) -> Terminal {
    send(postal(home, editor))
}

/// A Draft written in `t` and sent from the editor, started on the
/// Message List.
fn send(mut t: Terminal) -> Terminal {
    t.wait_until(listed).unwrap();
    t.send(Key::Char('c')).unwrap();
    t
}

/// The files in `dir`, by name.
fn files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut files: Vec<_> = entries.map(|entry| entry.unwrap().path()).collect();
    files.sort();
    files
}

fn message_id(message: &str) -> String {
    let parsed = MessageParser::default().parse(message.as_bytes()).unwrap();
    parsed.message_id().unwrap().to_owned()
}

/// The Message waiting in the Outbox; there is one.
fn waiting(home: &Home) -> String {
    let files = files(&home.outbox_dir());
    let messages: Vec<_> = files
        .iter()
        .filter(|path| path.extension().is_some_and(|e| e == "eml"))
        .collect();
    assert_eq!(messages.len(), 1, "{files:?}");
    fs::read_to_string(messages[0]).unwrap()
}

#[test]
fn a_message_sent_while_smtp_is_down_waits_in_the_outbox_until_it_is_back() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    smtp.down();
    let (home, editor) = (Home::for_servers(&imap, &smtp), SendingEditor::new(WRITTEN));
    let mut t = sent(&home, &editor);
    t.wait_until(|s| listed(s) && s.contains("1 outbox"))
        .unwrap();
    assert_eq!(files(&home.drafts_dir()), Vec::<PathBuf>::new());
    let id = message_id(&waiting(&home));

    // New mail ends the IDLE, and the sync after it sends the Outbox again.
    smtp.up();
    imap.deliver(FakeMessage::new("Bob", "Lunch", "2024-11-19T09:00:00Z"));
    t.wait_until(|s| s.contains("Lunch") && !s.contains("outbox"))
        .unwrap();
    quit(t);

    let received = smtp.received();
    assert_eq!(received.len(), 1);
    assert_eq!(message_id(&received[0].data), id, "the Message as queued");
    assert_eq!(files(&home.outbox_dir()), Vec::<PathBuf>::new());
}

// The Outbox is retried when a Folder shows, not ahead of every Folder
// Picker or Mark Read: each would wait out SMTP's timeouts first.
#[test]
fn opening_the_folder_picker_does_not_retry_the_outbox() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    smtp.down();
    let (home, editor) = (Home::for_servers(&imap, &smtp), SendingEditor::new(WRITTEN));
    let mut t = sent(&home, &editor);
    t.wait_until(|s| listed(s) && s.contains("1 outbox"))
        .unwrap();
    let tried = smtp.turned_away();
    imap.clear_commands();

    t.send(Key::Char('f')).unwrap();
    wait_for(|| imap.commands().iter().any(|c| c.starts_with("LIST")));
    quit(t);
    assert_eq!(smtp.turned_away(), tried);
}

#[test]
fn a_message_left_in_the_outbox_is_sent_after_a_restart() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    smtp.down();
    let (home, editor) = (Home::for_servers(&imap, &smtp), SendingEditor::new(WRITTEN));
    let mut t = sent(&home, &editor);
    t.wait_until(|s| listed(s) && s.contains("1 outbox"))
        .unwrap();
    quit(t);
    let id = message_id(&waiting(&home));

    smtp.up();
    let mut t = postal(&home, &editor);
    t.wait_until(|s| listed(s) && s.contains("Sent")).unwrap();
    assert!(!t.screen().contains("outbox"));
    quit(t);

    let received = smtp.received();
    assert_eq!(received.len(), 1);
    assert_eq!(message_id(&received[0].data), id, "the Message as queued");
    assert_eq!(files(&home.outbox_dir()), Vec::<PathBuf>::new());
}

#[test]
fn a_refused_message_goes_back_to_the_drafts_with_the_server_answer() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    smtp.refuse(REFUSAL);
    let (home, editor) = (Home::for_servers(&imap, &smtp), SendingEditor::new(WRITTEN));
    let mut t = sent(&home, &editor);
    t.wait_until(|s| listed(s) && s.contains("refused · back in Drafts"))
        .unwrap();
    assert!(!t.screen().contains("outbox"));
    quit(t);

    assert!(smtp.received().is_empty());
    assert_eq!(files(&home.outbox_dir()), Vec::<PathBuf>::new());
    let drafts = files(&home.drafts_dir());
    assert_eq!(drafts.len(), 2, "the Draft and its notes: {drafts:?}");
    assert_eq!(fs::read_to_string(&drafts[0]).unwrap(), WRITTEN);
    let notes = fs::read_to_string(&drafts[1]).unwrap();
    assert!(notes.contains("Message rejected by policy"), "{notes}");
}

// The copy in Sent is a step of its own: a connection lost on it must not
// hand the Message to SMTP again once the sync reconnects.
#[test]
fn a_message_smtp_accepted_is_never_sent_again_after_its_copy_fails() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    imap.without_gmail();
    imap.add_folder("Sent", &["\\Sent"], Vec::new());
    imap.cut_appends(true);
    let (home, editor) = (Home::for_servers(&imap, &smtp), SendingEditor::new(WRITTEN));
    let t = sent(&home, &editor);
    wait_for(|| imap.commands().iter().any(|c| c.starts_with("APPEND ")));
    assert_eq!(smtp.received().len(), 1);

    imap.cut_appends(false);
    wait_for(|| !imap.appended().is_empty());
    wait_for(|| files(&home.outbox_dir()).is_empty());
    quit(t);

    let (received, appended) = (smtp.received(), imap.appended());
    assert_eq!(received.len(), 1);
    assert_eq!(appended.len(), 1);
    assert_eq!(appended[0].0, "Sent");
    assert_eq!(message_id(&appended[0].1), message_id(&received[0].data));
}

// A refused copy is the server's to keep refusing: the Message SMTP took
// leaves the Outbox, where retrying would only meet the refusal again.
#[test]
fn a_refused_copy_in_sent_leaves_the_message_sent() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    imap.without_gmail();
    imap.add_folder("Sent", &["\\Sent"], Vec::new());
    imap.refuse(Refusal::Append);
    let (home, editor) = (Home::for_servers(&imap, &smtp), SendingEditor::new(WRITTEN));
    let t = sent(&home, &editor);
    wait_for(|| smtp.received().len() == 1 && files(&home.outbox_dir()).is_empty());
    quit(t);

    assert_eq!(imap.appended(), Vec::<(String, String)>::new());
    let log = fs::read_to_string(home.log_path()).unwrap();
    assert!(log.contains("saving a copy to Sent was refused"), "{log}");
}

// A wake drops the connection to start a fresh one. Dropped while SMTP
// had the Message, it would leave it claimed, and the next connection
// sends it again.
#[test]
fn a_wake_from_sleep_during_a_send_lets_it_finish_and_go_out_once() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    // Longer than between wakes, so every Send overlaps one.
    smtp.stall(Duration::from_secs(4));
    let (home, editor) = (Home::for_servers(&imap, &smtp), SendingEditor::new(WRITTEN));
    let t = send(waking(&home, &editor, "2"));
    wait_for(|| smtp.received().len() == 1 && files(&home.outbox_dir()).is_empty());
    quit(t);

    assert_eq!(smtp.received().len(), 1);
}

// lettre bounds only the connect: a server that goes silent mid-Send
// would hold the Message, and a takeover waiting on it, for good.
#[test]
fn a_send_to_a_silent_server_gives_up_and_waits_in_the_outbox() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    smtp.stall(Duration::from_secs(60));
    let (home, editor) = (Home::for_servers(&imap, &smtp), SendingEditor::new(WRITTEN));
    let t = home
        .terminal()
        .size(100, 30)
        .env("EDITOR", editor.command())
        .env("POSTAL_SEND_DELAY", "0")
        .env("POSTAL_SMTP_PATIENCE", "1")
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    let mut t = send(t);
    t.wait_until(|s| listed(s) && s.contains("1 outbox"))
        .unwrap();
    wait_for(|| !smtp.received().is_empty());
    wait_for(|| {
        files(&home.outbox_dir())
            .iter()
            .any(|f| f.extension().is_some_and(|e| e == "eml"))
    });
    quit(t);
}

// A large Message is given time to upload on top of the patience: a
// slow line must not cut it short and send it again.
#[test]
fn a_large_message_has_longer_than_the_patience_to_go_out() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    smtp.stall(Duration::from_secs(2));
    // Three seconds of upload at the slowest rate allowed.
    let large = format!("{WRITTEN}{}\n", "x".repeat(3 * 64 * 1024));
    let (home, editor) = (Home::for_servers(&imap, &smtp), SendingEditor::new(&large));
    let t = home
        .terminal()
        .size(100, 30)
        .env("EDITOR", editor.command())
        .env("POSTAL_SEND_DELAY", "0")
        .env("POSTAL_SMTP_PATIENCE", "1")
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    let mut t = send(t);
    t.wait_until(|s| s.contains("Sent")).unwrap();
    quit(t);
    assert_eq!(smtp.received().len(), 1);
    assert_eq!(files(&home.outbox_dir()), Vec::<PathBuf>::new());
}

fn held(screen: &Screen) -> bool {
    screen.contains("u to undo")
}

#[test]
fn a_held_message_reaches_smtp_once_its_window_is_over() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let (home, editor) = (Home::for_servers(&imap, &smtp), SendingEditor::new(WRITTEN));
    let mut t = send(holding(&home, &editor, "1.5"));
    t.wait_until(|s| held(s) && s.contains("sent in ")).unwrap();
    assert!(smtp.received().is_empty(), "sent inside the window");

    t.wait_until(|s| s.contains("Sent") && !held(s)).unwrap();
    quit(t);
    assert_eq!(smtp.received().len(), 1);
    assert_eq!(files(&home.outbox_dir()), Vec::<PathBuf>::new());
}

// A countdown standing still would not say how long `u` has left. Its last
// seconds come after the sync's spare work, whose steps redraw the screen too.
#[test]
fn a_held_send_counts_its_seconds_down() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let (home, editor) = (Home::for_servers(&imap, &smtp), SendingEditor::new(WRITTEN));
    let mut t = send(holding(&home, &editor, "8"));
    for left in ["sent in 3s", "sent in 2s", "sent in 1s"] {
        t.wait_until(|s| s.contains(left)).unwrap();
    }

    t.wait_until(|s| s.contains("Sent") && !held(s)).unwrap();
    quit(t);
}

// New mail ends the IDLE and the sync after it flushes the Outbox, which
// must leave a Message still held.
#[test]
fn a_held_message_stays_through_a_flush_inside_its_window() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let (home, editor) = (Home::for_servers(&imap, &smtp), SendingEditor::new(WRITTEN));
    let mut t = send(holding(&home, &editor, "3"));
    t.wait_until(held).unwrap();
    imap.deliver(FakeMessage::new("Bob", "Lunch", "2024-11-19T09:00:00Z"));
    t.wait_until(|s| s.contains("Lunch")).unwrap();
    assert!(smtp.received().is_empty(), "sent inside the window");

    t.wait_until(|s| s.contains("Sent") && !held(s)).unwrap();
    quit(t);
    assert_eq!(smtp.received().len(), 1);
}

#[test]
fn u_inside_the_window_gives_the_draft_back_and_nothing_is_sent() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let (home, editor) = (Home::for_servers(&imap, &smtp), SendingEditor::new(WRITTEN));
    let mut t = send(holding(&home, &editor, "2"));
    t.wait_until(held).unwrap();
    // Sent from the editor, it comes back to a preview all the same.
    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| s.contains(" Draft ") && s.contains("y send"))
        .unwrap();

    assert!(smtp.received().is_empty());
    assert_eq!(files(&home.outbox_dir()), Vec::<PathBuf>::new());
    // One Account and no Reply: the Draft has no notes to give back.
    let drafts = files(&home.drafts_dir());
    assert_eq!(drafts.len(), 1, "{drafts:?}");
    assert_eq!(fs::read_to_string(&drafts[0]).unwrap(), WRITTEN);

    // Taken back, it is a Draft like any other: sent again, it leaves once.
    // This window ends after the first, which a Message left would leave on.
    t.send(Key::Char('y')).unwrap();
    t.wait_until(|s| s.contains("Sent") && !held(s)).unwrap();
    quit(t);
    assert_eq!(smtp.received().len(), 1);
}

#[test]
fn u_after_the_send_leaves_the_outbox_alone() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let (home, editor) = (Home::for_servers(&imap, &smtp), SendingEditor::new(WRITTEN));
    let mut t = send(holding(&home, &editor, "0.3"));
    t.wait_until(|s| s.contains("Sent") && !held(s)).unwrap();
    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| s.contains("nothing to undo")).unwrap();
    quit(t);

    assert_eq!(smtp.received().len(), 1);
    assert_eq!(files(&home.drafts_dir()), Vec::<PathBuf>::new());
    assert_eq!(files(&home.outbox_dir()), Vec::<PathBuf>::new());
}

#[test]
fn a_held_message_survives_a_restart_and_is_sent_once() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let (home, editor) = (Home::for_servers(&imap, &smtp), SendingEditor::new(WRITTEN));
    let mut t = send(holding(&home, &editor, "2"));
    t.wait_until(held).unwrap();
    t.send(Key::Ctrl('c')).unwrap();
    assert!(t.wait_exit().unwrap().success());
    let text = t.screen().text();
    assert!(text.contains("leaves on the next sync"), "{text}");
    assert!(smtp.received().is_empty());
    let id = message_id(&waiting(&home));

    let mut t = holding(&home, &editor, "2");
    t.wait_until(|s| listed(s) && s.contains("Sent")).unwrap();
    quit(t);
    let received = smtp.received();
    assert_eq!(received.len(), 1);
    assert_eq!(message_id(&received[0].data), id, "the Message as queued");
    assert_eq!(files(&home.outbox_dir()), Vec::<PathBuf>::new());
}

#[test]
fn local_drafts_shows_how_long_a_held_send_has_left() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let (home, editor) = (Home::for_servers(&imap, &smtp), SendingEditor::new(WRITTEN));
    let mut t = send(holding(&home, &editor, "8"));
    t.wait_until(held).unwrap();
    t.send(Key::Char('f')).unwrap();
    t.send_str("local").unwrap();
    t.wait_until(|s| s.contains("Local Drafts")).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains(" Local Drafts ") && s.contains("Plans") && s.contains(" in "))
        .unwrap();
    let row = t.screen().text();
    let row = row.lines().find(|line| line.contains("Plans")).unwrap();
    assert!(
        ["in 8s", "in 7s", "in 6s"]
            .iter()
            .any(|left| row.contains(left)),
        "{row}"
    );
    quit(t);
}

/// Sets the mode of `dir`.
fn chmod(dir: &Path, mode: u32) {
    fs::set_permissions(dir, fs::Permissions::from_mode(mode)).unwrap();
}

// SMTP's claim renames the Message: an Undo while it goes out finds it
// gone, so it neither comes back as a Draft nor goes out twice.
#[test]
fn u_while_smtp_has_the_message_takes_nothing_back() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    smtp.stall(Duration::from_secs(3));
    let (home, editor) = (Home::for_servers(&imap, &smtp), SendingEditor::new(WRITTEN));
    let mut t = send(holding(&home, &editor, "0.3"));
    wait_for(|| {
        files(&home.outbox_dir())
            .iter()
            .any(|f| f.extension().is_some_and(|e| e == "sending"))
    });
    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| s.contains("Sent")).unwrap();
    quit(t);
    assert_eq!(smtp.received().len(), 1);
    assert_eq!(files(&home.drafts_dir()), Vec::<PathBuf>::new());
}

// IDLE ends for the hold alone: one that ran out before it began would leave
// the Message there until something else ended it.
#[test]
fn a_hold_that_runs_out_as_new_mail_is_fetched_is_sent_after_it() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let (home, editor) = (Home::for_servers(&imap, &smtp), SendingEditor::new(WRITTEN));
    let mut t = send(holding(&home, &editor, "2"));
    t.wait_until(held).unwrap();
    imap.stall(Stall::Since);
    imap.clear_commands();
    imap.deliver(FakeMessage::new("Bob", "Lunch", "2024-11-19T09:00:00Z"));
    wait_for(|| imap.commands().iter().any(|c| c.contains(":* ")));
    std::thread::sleep(Duration::from_secs(2));
    assert!(smtp.received().is_empty());

    imap.release();
    wait_for(|| smtp.received().len() == 1);
    quit(t);
}

// A Drafts directory that refuses the Message is no Send already gone.
#[test]
fn u_the_drafts_refuse_says_the_send_could_not_be_taken_back() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let (home, editor) = (Home::for_servers(&imap, &smtp), SendingEditor::new(WRITTEN));
    let mut t = send(holding(&home, &editor, "3"));
    t.wait_until(held).unwrap();
    chmod(&home.drafts_dir(), 0o500);
    t.send(Key::Char('u')).unwrap();
    let shown = t.wait_until(|s| s.contains("could not take the Send back"));
    chmod(&home.drafts_dir(), 0o700);
    shown.unwrap();
    quit(t);
}

// An Outbox that refuses the claim leaves the Message where it is and
// says why in the log, rather than passing it over as taken back.
#[test]
fn a_claim_the_outbox_refuses_is_logged() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let (home, editor) = (Home::for_servers(&imap, &smtp), SendingEditor::new(WRITTEN));
    let mut t = send(holding(&home, &editor, "1"));
    t.wait_until(held).unwrap();
    chmod(&home.outbox_dir(), 0o500);
    let logged = std::panic::catch_unwind(|| {
        wait_for(|| {
            fs::read_to_string(home.log_path())
                .is_ok_and(|log| log.contains("failed: Permission denied"))
        });
    });
    chmod(&home.outbox_dir(), 0o700);
    assert!(logged.is_ok());
    assert!(smtp.received().is_empty());
    quit(t);
}
