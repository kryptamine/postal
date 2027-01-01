//! Move with `m` through the Folder Picker and Archive with `e`, through
//! the fake server's `UID MOVE`, and their Undo with `u`.

use crate::support;

use std::fs;

use support::{
    escape,
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage, INBOX, Outage, Stall},
    home::Home,
    picker::{move_keys, move_rows, mover, show_until},
    postal, quit,
    screen::{hint_line, list},
    wait_for,
};
use termlens::{Key, Terminal};

const ARCHIVE: &str = "Archive";
const ALL_MAIL: &str = "[Gmail]/All Mail";
const SAVED: &str = "Saved";

fn message(sender: &'static str, subject: &str, date: &str) -> FakeMessage {
    FakeMessage::new(sender, subject, date).body(FakeBody::plain(&format!("Body of {subject}")))
}

/// An Inbox of three Threads, newest first: Carol's, Bob's and Alice's,
/// beside an empty Work Folder.
fn server() -> FakeImap {
    let server = FakeImap::start(vec![
        message("Alice", "Oldest", "2024-03-01T09:00:00Z"),
        message("Bob", "Middle", "2024-03-02T09:00:00Z"),
        message("Carol", "Newest", "2024-03-03T09:00:00Z"),
    ]);
    server.add_folder("Work", &[], vec![]);
    server
}

/// Started on the newest Message's Preview, with the sync idling.
fn ready(server: &FakeImap, home: &Home) -> Terminal {
    let mut t = postal(home);
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    t
}

/// The `UID MOVE` and `UID COPY` commands sent, in order.
fn moves(server: &FakeImap) -> Vec<String> {
    server
        .commands()
        .into_iter()
        .filter(|c| c.starts_with("UID MOVE") || c.starts_with("UID COPY"))
        .collect()
}

/// Moves the selected Thread to the Folder the picker finds for `query`.
fn move_to(t: &mut Terminal, query: &str) {
    t.send(Key::Char('m')).unwrap();
    t.wait_until(|s| !mover(s).is_empty()).unwrap();
    t.send_str(query).unwrap();
    t.snapshot_after(|s| {
        mover(s).first().is_some_and(|q| q.ends_with(query)) && !move_rows(s).is_empty()
    })
    .unwrap();
    t.send(Key::Enter).unwrap();
}

#[test]
fn m_moves_the_selected_thread_to_the_folder_picked() {
    let server = server();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Char('m')).unwrap();
    let screen = t
        .snapshot_after(|s| move_rows(s).iter().any(|r| r.contains("Work")))
        .unwrap();
    // The Folder the Messages are in is no place to move them.
    assert_eq!(move_keys(&screen), "enter move here · esc cancel");
    assert!(
        !move_rows(&screen).iter().any(|r| r.contains("Inbox")),
        "{screen}"
    );
    escape(&mut t, |s| mover(s).is_empty());

    move_to(&mut t, "work");
    let screen = t
        .snapshot_after(|s| !list(s).contains("Newest") && s.contains("Body of Middle"))
        .unwrap();
    assert!(
        hint_line(&screen).contains("moved to Work · u to undo"),
        "{screen}"
    );
    wait_for(|| server.subjects("Work") == ["Newest"]);
    quit(t);
    assert_eq!(server.subjects(INBOX), ["Oldest", "Middle"]);
    assert_eq!(
        moves(&server),
        [format!("UID MOVE {} \"Work\"", FIRST_UID + 2)]
    );
}

#[test]
fn u_moves_a_moved_thread_back() {
    let server = server();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    move_to(&mut t, "work");
    wait_for(|| server.subjects("Work") == ["Newest"]);

    t.send(Key::Char('u')).unwrap();
    let screen = t
        .snapshot_after(|s| list(s).contains("Newest") && s.contains("Body of Newest"))
        .unwrap();
    assert!(hint_line(&screen).contains("restored"), "{screen}");
    wait_for(|| server.subjects("Work").is_empty() && server.subjects(INBOX).len() == 3);
    quit(t);
}

#[test]
fn e_archives_to_the_folder_with_the_archive_role() {
    let server = server();
    server.without_gmail();
    // Named otherwise: only its special use says it is the archive.
    server.add_folder(SAVED, &["\\Archive"], vec![]);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Char('e')).unwrap();
    let screen = t
        .snapshot_after(|s| !list(s).contains("Newest") && s.contains("Body of Middle"))
        .unwrap();
    assert!(
        hint_line(&screen).contains("archived · u to undo"),
        "{screen}"
    );
    wait_for(|| server.subjects(SAVED) == ["Newest"]);

    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| list(s).contains("Newest")).unwrap();
    wait_for(|| server.subjects(SAVED).is_empty() && server.subjects(INBOX).len() == 3);
    quit(t);
}

// Gmail has no Archive Folder: archiving moves to All Mail, which takes the
// Inbox label off, and the Undo copies it back, adding the label again.
#[test]
fn on_gmail_archive_takes_the_inbox_label_off_and_undo_puts_it_back() {
    let server = server();
    server.add_all_mail(ALL_MAIL);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Char('e')).unwrap();
    t.wait_until(|s| !list(s).contains("Newest") && hint_line(s).contains("archived"))
        .unwrap();
    wait_for(|| server.subjects(INBOX) == ["Oldest", "Middle"]);
    assert_eq!(server.subjects(ALL_MAIL), ["Oldest", "Middle", "Newest"]);

    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| list(s).contains("Newest")).unwrap();
    wait_for(|| server.subjects(INBOX).len() == 3);
    quit(t);
    assert_eq!(server.subjects(ALL_MAIL), ["Oldest", "Middle", "Newest"]);
    let moves = moves(&server);
    assert_eq!(
        moves[0],
        format!("UID MOVE {} \"{ALL_MAIL}\"", FIRST_UID + 2)
    );
    assert_eq!(moves[1], format!("UID COPY {} \"INBOX\"", FIRST_UID + 2));
}

#[test]
fn archive_in_the_archive_does_nothing() {
    let server = server();
    server.add_folder(
        ARCHIVE,
        &["\\Archive"],
        vec![message("Eve", "Filed", "2024-01-01T09:00:00Z")],
    );
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    show_until(&mut t, "archive", " Archive · ", "Body of Filed");

    t.send(Key::Char('e')).unwrap();
    t.wait_until(|s| hint_line(s).contains("already archived"))
        .unwrap();
    quit(t);
    assert_eq!(moves(&server), Vec::<String>::new());
}

#[test]
fn without_an_archive_folder_the_archive_is_taken_back() {
    let server = server();
    server.without_gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Char('e')).unwrap();
    let screen = t
        .snapshot_after(|s| {
            hint_line(s).contains("no Archive Folder") && list(s).contains("Newest")
        })
        .unwrap();
    quit(t);
    assert!(moves(&server).is_empty(), "{screen}");
}

// A move made offline waits in the Cache, across a restart.
#[test]
fn a_move_made_offline_reaches_the_server_on_the_next_run() {
    let server = server();
    let home = Home::for_server(&server);
    // The first run lists the Folders into the Cache, for the picker.
    let mut t = ready(&server, &home);
    t.send(Key::Char('m')).unwrap();
    t.wait_until(|s| move_rows(s).iter().any(|r| r.contains("Work")))
        .unwrap();
    quit(t);
    server.fail(Outage::Offline);

    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();
    move_to(&mut t, "work");
    t.wait_until(|s| !list(s).contains("Newest")).unwrap();
    quit(t);

    server.recover();
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Body of Middle")).unwrap();
    wait_for(|| server.subjects("Work") == ["Newest"]);
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    let screen = t.snapshot_after(|_| true).unwrap();
    quit(t);
    assert!(!list(&screen).contains("Newest"), "{screen}");
}

// One pass makes every queued move: each goes to its own role's Folder,
// and on Gmail an Archive Folder, where one is listed, beats All Mail.
#[test]
fn an_archive_and_a_delete_made_offline_each_reach_their_folder() {
    let server = server();
    server.add_folder(ARCHIVE, &["\\Archive"], vec![]);
    server.add_folder("[Gmail]/Trash", &["\\Trash"], vec![]);
    server.add_all_mail(ALL_MAIL);
    let home = Home::for_server(&server);
    quit(ready(&server, &home));
    server.fail(Outage::Offline);

    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();
    t.send(Key::Char('e')).unwrap();
    t.wait_until(|s| !list(s).contains("Newest") && s.contains("Body of Middle"))
        .unwrap();
    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| !list(s).contains("Middle")).unwrap();
    quit(t);

    server.recover();
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Body of Oldest")).unwrap();
    wait_for(|| server.subjects(INBOX) == ["Oldest"]);
    quit(t);
    assert_eq!(server.subjects(ARCHIVE), ["Newest"]);
    assert_eq!(server.subjects("[Gmail]/Trash"), ["Middle"]);
}

// All Mail never loses what an Archive's Undo copies back to the Inbox.
#[test]
fn after_a_gmail_archive_is_undone_all_mail_still_lists_the_message() {
    let server = server();
    server.add_all_mail(ALL_MAIL);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    show_until(&mut t, "all mail", " All Mail · ", "Body of Newest");
    show_until(&mut t, "inbox", " Inbox · ", "Body of Newest");

    t.send(Key::Char('e')).unwrap();
    t.wait_until(|s| !list(s).contains("Newest")).unwrap();
    wait_for(|| server.subjects(INBOX).len() == 2);
    t.send(Key::Char('u')).unwrap();
    wait_for(|| server.subjects(INBOX).len() == 3);
    show_until(&mut t, "all mail", " All Mail · ", "Body of Newest");
    let screen = t.snapshot_after(|s| list(s).contains("Newest")).unwrap();
    quit(t);
    assert!(list(&screen).contains("Middle"), "{screen}");
}

// On Gmail a move between labels is a `UID MOVE` all the same, and its Undo
// moves it back by the UID the label gave it.
#[test]
fn on_gmail_a_move_to_a_label_and_its_undo_are_moves() {
    let server = server();
    server.add_all_mail(ALL_MAIL);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    move_to(&mut t, "work");
    wait_for(|| server.subjects("Work") == ["Newest"]);

    t.send(Key::Char('u')).unwrap();
    wait_for(|| server.subjects(INBOX).len() == 3 && server.subjects("Work").is_empty());
    quit(t);
    assert_eq!(server.subjects(ALL_MAIL), ["Oldest", "Middle", "Newest"]);
    let moves = moves(&server);
    assert_eq!(moves[0], format!("UID MOVE {} \"Work\"", FIRST_UID + 2));
    assert!(
        moves[1].starts_with("UID MOVE ") && moves[1].ends_with(" \"INBOX\""),
        "{moves:#?}"
    );
}

// Without SPECIAL-USE, as on iCloud, the Folder named Archive is the one.
#[test]
fn without_special_use_archive_goes_to_the_folder_named_archive() {
    let server = server();
    server.without_gmail();
    server.add_folder(ARCHIVE, &[], vec![]);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Char('e')).unwrap();
    wait_for(|| server.subjects(ARCHIVE) == ["Newest"]);
    quit(t);
    assert_eq!(server.subjects(INBOX), ["Oldest", "Middle"]);
}

// On Gmail a Delete from All Mail is a move to Trash, which All Mail
// never stops a Message from taking.
#[test]
fn on_gmail_a_delete_in_all_mail_moves_to_trash() {
    let server = server();
    server.add_all_mail(ALL_MAIL);
    server.add_folder("[Gmail]/Trash", &["\\Trash"], vec![]);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    show_until(&mut t, "all mail", " All Mail · ", "Body of Newest");

    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| !list(s).contains("Newest")).unwrap();
    wait_for(|| server.subjects("[Gmail]/Trash") == ["Newest"]);
    quit(t);
    assert_eq!(server.subjects(INBOX), ["Oldest", "Middle"]);
}

#[test]
fn undo_brings_back_the_last_thread_archived_off_the_inbox() {
    let server = FakeImap::start(vec![message("Carol", "Newest", "2024-03-03T09:00:00Z")]);
    server.without_gmail();
    server.add_folder(ARCHIVE, &["\\Archive"], vec![]);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Char('e')).unwrap();
    wait_for(|| server.subjects(ARCHIVE) == ["Newest"]);
    // The resync of an Inbox the archive emptied fetches it as if first.
    t.send(Key::Ctrl('r')).unwrap();
    wait_for(|| {
        fs::read_to_string(home.log_path()).is_ok_and(|log| log.contains("INBOX is empty"))
    });
    t.wait_until(|s| !list(s).contains("Newest")).unwrap();

    t.send(Key::Char('u')).unwrap();
    let screen = t
        .snapshot_after(|s| hint_line(s).contains("restored") || hint_line(s).contains("nothing"))
        .unwrap();
    assert!(hint_line(&screen).contains("restored"), "{screen}");
    wait_for(|| server.subjects(ARCHIVE).is_empty() && server.subjects(INBOX) == ["Newest"]);
    quit(t);
}

fn cached(home: &Home, sql: &str) -> i64 {
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    cache.query_row(sql, [], |row| row.get(0)).unwrap()
}

/// Newest moved to Work, which the fetch connection, held on a body, has
/// yet to fetch for the first time.
fn moved_ahead_of_the_first_fetch(server: &FakeImap, home: &Home) -> Terminal {
    server.without_gmail();
    server.stall(Stall::Body);
    let mut t = postal(home);
    t.wait_until(|s| list(s).contains("Newest")).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    move_to(&mut t, "work");
    wait_for(|| server.subjects("Work") == ["Newest"]);
    let named = "SELECT count(*) FROM moved WHERE at_away AND at_uid IS NOT NULL";
    wait_for(|| cached(home, named) == 1);
    t
}

const IN_WORK: &str = "SELECT count(*) FROM message WHERE mailbox = 'Work'";

// The first fetch of a Folder gives it a UIDVALIDITY in the Cache, the one
// the move was told: its UIDs still name what was moved there.
#[test]
fn an_undo_reaches_a_folder_fetched_for_the_first_time_since() {
    let server = server();
    let home = Home::for_server(&server);
    let mut t = moved_ahead_of_the_first_fetch(&server, &home);
    server.release();
    wait_for(|| cached(&home, IN_WORK) == 1);

    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| hint_line(s).contains("restored")).unwrap();
    wait_for(|| server.subjects("Work").is_empty() && server.subjects(INBOX).len() == 3);
    quit(t);
}

// The Cache never knew the UIDVALIDITY the move was told, so only the move
// itself can tell that its UID is a stranger's by now.
#[test]
fn an_undo_leaves_a_folder_renumbered_before_its_first_fetch() {
    let server = server();
    let home = Home::for_server(&server);
    let mut t = moved_ahead_of_the_first_fetch(&server, &home);
    let stranger = |_| message("Yan", "Stranger", "2024-02-01T09:00:00Z");
    server.renumber_folder("Work", (1..=FIRST_UID).map(stranger).collect());
    server.release();
    wait_for(|| cached(&home, IN_WORK) >= 100);

    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| hint_line(s).contains("nothing to undo"))
        .unwrap();
    quit(t);
    assert_eq!(moves(&server).len(), 1, "{:#?}", moves(&server));
}
