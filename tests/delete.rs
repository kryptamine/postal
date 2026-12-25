//! Delete with `Backspace` and Undo with `u`, through the fake server's
//! `UID MOVE` to Trash and back.

use crate::support;

use std::time::Duration;

use support::{
    escape,
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage, INBOX, Outage, Refusal, Stall},
    home::Home,
    picker::{show_until, wait_picked},
    postal, quit,
    screen::{hint_line, list},
    wait_for,
};
use termlens::{Key, Terminal};

const TRASH: &str = "[Gmail]/Trash";

fn message(sender: &'static str, subject: &str, date: &str) -> FakeMessage {
    FakeMessage::new(sender, subject, date).body(FakeBody::plain(&format!("Body of {subject}")))
}

/// An Inbox of three Threads, newest first: Carol's, Bob's and Alice's,
/// beside an empty Trash.
fn server() -> FakeImap {
    let server = FakeImap::start(vec![
        message("Alice", "Oldest", "2024-03-01T09:00:00Z"),
        message("Bob", "Middle", "2024-03-02T09:00:00Z"),
        message("Carol", "Newest", "2024-03-03T09:00:00Z"),
    ]);
    server.add_folder(TRASH, &["\\Trash"], vec![]);
    server
}

/// Started on the newest Message's Preview, with the sync idling.
fn ready(server: &FakeImap, home: &Home, newest: &str) -> Terminal {
    let mut t = postal(home);
    t.wait_until(|s| s.contains(&format!("Body of {newest}")))
        .unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    t
}

fn idles(server: &FakeImap) -> usize {
    server.commands().iter().filter(|c| *c == "IDLE").count()
}

/// The `UID MOVE` commands sent, in order.
fn moves(server: &FakeImap) -> Vec<String> {
    server
        .commands()
        .into_iter()
        .filter(|c| c.starts_with("UID MOVE"))
        .collect()
}

#[test]
fn backspace_moves_the_selected_thread_to_trash_and_selects_the_next() {
    let server = server();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");

    t.send(Key::Backspace).unwrap();
    let screen = t
        .snapshot_after(|s| !list(s).contains("Newest") && s.contains("Body of Middle"))
        .unwrap();
    assert!(
        hint_line(&screen).contains("deleted · u to undo"),
        "{screen}"
    );
    wait_for(|| server.subjects(TRASH) == ["Newest"]);
    quit(t);
    assert_eq!(server.subjects(INBOX), ["Oldest", "Middle"]);
    assert_eq!(
        moves(&server),
        [format!("UID MOVE {} \"{TRASH}\"", FIRST_UID + 2)]
    );
}

// Deleting the bottom row leaves the selection on the row above it.
// With no Thread to take, Backspace says nothing: the reason it may give,
// a Message only in another Folder, is the cursor's in Reading.
#[test]
fn backspace_in_an_empty_folder_says_nothing() {
    let server = FakeImap::start(Vec::new());
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Inbox is empty")).unwrap();
    t.send(Key::Backspace).unwrap();
    t.send(Key::Char('?')).unwrap();
    let screen = t.snapshot_after(|s| s.contains("┌ Help ")).unwrap();
    assert!(!hint_line(&screen).contains("another Folder"), "{screen}");
    escape(&mut t, |s| !s.contains("┌ Help "));
    quit(t);
}

#[test]
fn deleting_the_last_row_selects_the_one_above() {
    let server = server();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    t.send(Key::Char('G')).unwrap();
    t.wait_until(|s| s.contains("Body of Oldest")).unwrap();

    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| !list(s).contains("Oldest") && s.contains("Body of Middle"))
        .unwrap();
    wait_for(|| server.subjects(TRASH) == ["Oldest"]);
    quit(t);
}

#[test]
fn delete_takes_every_message_of_the_thread() {
    let server = FakeImap::start(vec![
        message("Alice", "Plans", "2024-03-01T09:00:00Z").in_thread(0),
        message("Dana", "Elsewhere", "2024-03-01T10:00:00Z"),
        message("Bob", "Re: Plans", "2024-03-02T09:00:00Z").in_thread(0),
    ]);
    server.add_folder(TRASH, &["\\Trash"], vec![]);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Re: Plans");

    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| !list(s).contains("Plans") && s.contains("Body of Elsewhere"))
        .unwrap();
    wait_for(|| server.subjects(TRASH).len() == 2);
    quit(t);
    assert_eq!(server.subjects(INBOX), ["Elsewhere"]);
    assert_eq!(
        moves(&server),
        [format!(
            "UID MOVE {},{} \"{TRASH}\"",
            FIRST_UID,
            FIRST_UID + 2
        )]
    );
}

#[test]
fn in_reading_delete_takes_the_message_at_the_cursor() {
    let server = FakeImap::start(vec![
        message("Alice", "Plans", "2024-03-01T09:00:00Z").in_thread(0),
        message("Bob", "Re: Plans", "2024-03-02T09:00:00Z").in_thread(0),
        message("Dana", "Elsewhere", "2024-02-01T10:00:00Z"),
    ]);
    server.add_folder(TRASH, &["\\Trash"], vec![]);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Re: Plans");
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.row_text(0).contains(" 2/2 ")).unwrap();

    t.send(Key::Backspace).unwrap();
    let screen = t
        .snapshot_after(|s| s.row_text(0).contains(" 1/1 ") && !s.contains("Body of Re: Plans"))
        .unwrap();
    assert!(screen.contains("Body of Plans"), "{screen}");
    wait_for(|| server.subjects(TRASH) == ["Re: Plans"]);

    // The Thread's last Message gone, the list is back.
    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| s.contains("Body of Elsewhere") && !list(s).contains("Plans"))
        .unwrap();
    wait_for(|| server.subjects(TRASH).len() == 2);
    quit(t);
}

#[test]
fn u_undoes_the_latest_delete_and_then_the_one_before() {
    let server = server();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| s.contains("Body of Middle")).unwrap();
    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| s.contains("Body of Oldest")).unwrap();
    wait_for(|| server.subjects(TRASH).len() == 2);

    t.send(Key::Char('u')).unwrap();
    let screen = t
        .snapshot_after(|s| list(s).contains("Middle") && s.contains("Body of Middle"))
        .unwrap();
    assert!(hint_line(&screen).contains("restored"), "{screen}");
    assert!(!list(&screen).contains("Newest"), "{screen}");
    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| list(s).contains("Newest") && s.contains("Body of Newest"))
        .unwrap();
    wait_for(|| server.subjects(TRASH).is_empty() && server.subjects(INBOX).len() == 3);

    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| hint_line(s).contains("nothing to undo"))
        .unwrap();
    // The resync swaps in the UIDs the server gave the restored Messages.
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| s.contains("Body of Middle")).unwrap();
    quit(t);
    // Counted by UID: two Undos queued together go out as one `UID MOVE`.
    let moves = moves(&server);
    let back: usize = moves
        .iter()
        .filter_map(|m| m.strip_suffix(" \"INBOX\""))
        .map(|m| m.trim_start_matches("UID MOVE ").split(',').count())
        .sum();
    assert_eq!(back, 2, "{moves:#?}");
}

#[test]
fn an_undo_in_another_folder_restores_to_where_the_delete_was() {
    let server = server();
    server.add_folder(
        "Work",
        &[],
        vec![message("Erin", "Standup", "2024-02-02T09:00:00Z")],
    );
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| s.contains("Body of Middle")).unwrap();
    wait_for(|| server.subjects(TRASH) == ["Newest"]);
    show_until(&mut t, "work", " Work · ", "Body of Standup");

    t.send(Key::Char('u')).unwrap();
    let screen = t
        .snapshot_after(|s| hint_line(s).contains("restored to Inbox"))
        .unwrap();
    assert!(screen.row_text(0).contains(" Work · "), "{screen}");
    wait_for(|| server.subjects(INBOX).len() == 3);
    show_until(&mut t, "inbox", " Inbox · ", "Body of Middle");
    t.wait_until(|s| list(s).contains("Newest")).unwrap();
    quit(t);
}

/// The subjects the Cache holds in `folder`, oldest first.
fn cached_subjects(home: &Home, folder: &str) -> Vec<String> {
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    let mut statement = cache
        .prepare("SELECT subject FROM message WHERE mailbox = ?1 ORDER BY uid")
        .unwrap();
    let rows = statement.query_map([folder], |row| row.get(0));
    rows.unwrap().map(Result::unwrap).collect()
}

// A Trash synced before shows a deleted Message on opening, not only
// after the resync its opening starts.
#[test]
fn a_delete_reaches_a_cached_trash_before_it_is_opened() {
    let server = server();
    server.deliver_to(TRASH, message("Eve", "Junked", "2024-01-01T09:00:00Z"));
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    show_until(&mut t, "trash", " Trash · ", "Body of Junked");
    show_until(&mut t, "inbox", " Inbox · ", "Body of Newest");

    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| !list(s).contains("Newest")).unwrap();
    wait_for(|| cached_subjects(&home, TRASH) == ["Junked", "Newest"]);
    quit(t);
}

/// Trash holding Eve's Message, shown, with the Inbox untouched.
fn in_trash(server: &FakeImap, home: &Home) -> Terminal {
    let mut t = ready(server, home, "Newest");
    show_until(&mut t, "trash", " Trash · ", "Body of Junked");
    t
}

fn trashed() -> (FakeImap, Home) {
    let server = server();
    server.deliver_to(TRASH, message("Eve", "Junked", "2024-01-01T09:00:00Z"));
    let home = Home::for_server(&server);
    (server, home)
}

/// The commands that erase: a `\Deleted` flag and an expunge.
fn erases(server: &FakeImap) -> Vec<String> {
    server
        .commands()
        .into_iter()
        .filter(|c| c.contains("\\Deleted") || c.starts_with("UID EXPUNGE"))
        .collect()
}

// A Delete Forever has no Undo, so one keypress alone must never erase.
#[test]
fn one_backspace_in_trash_only_asks() {
    let (server, home) = trashed();
    let mut t = in_trash(&server, &home);

    t.send(Key::Backspace).unwrap();
    let screen = t
        .snapshot_after(|s| hint_line(s).contains("Backspace again to delete forever"))
        .unwrap();
    assert!(list(&screen).contains("Junked"), "{screen}");
    quit(t);
    assert_eq!(erases(&server), Vec::<String>::new());
    assert_eq!(server.subjects(TRASH), ["Junked"]);
}

#[test]
fn a_second_backspace_in_trash_deletes_forever() {
    let (server, home) = trashed();
    let mut t = in_trash(&server, &home);

    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| hint_line(s).contains("Backspace again"))
        .unwrap();
    t.send(Key::Backspace).unwrap();
    let screen = t.snapshot_after(|s| !list(s).contains("Junked")).unwrap();
    let hint = hint_line(&screen);
    assert!(hint.contains("deleted forever"), "{screen}");
    assert!(!hint.contains("u to undo"), "{screen}");
    wait_for(|| server.subjects(TRASH).is_empty());

    // The Undo stack holds nothing of it to bring back.
    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| hint_line(s).contains("nothing to undo"))
        .unwrap();
    quit(t);
    assert_eq!(
        erases(&server),
        [
            format!("UID STORE {FIRST_UID} +FLAGS.SILENT (\\Deleted)"),
            format!("UID EXPUNGE {FIRST_UID}"),
        ]
    );
    assert_eq!(moves(&server), Vec::<String>::new());
}

// A Search lists a match in Trash too, where Trash's rule holds: moving it
// to Trash again would do nothing, and one keypress must never erase.
#[test]
fn backspace_on_a_match_in_trash_asks_twice_and_erases() {
    let (server, home) = trashed();
    let mut t = ready(&server, &home, "Newest");

    t.send(Key::Char('/')).unwrap();
    t.send_str("junked").unwrap();
    t.wait_until(|s| s.contains("Body of Junked")).unwrap();
    t.send(Key::Enter).unwrap();
    t.send(Key::Backspace).unwrap();
    let screen = t
        .snapshot_after(|s| hint_line(s).contains("Backspace again to delete forever"))
        .unwrap();
    assert!(list(&screen).contains("Junked"), "{screen}");
    assert_eq!(erases(&server), Vec::<String>::new());

    t.send(Key::Backspace).unwrap();
    let screen = t
        .snapshot_after(|s| hint_line(s).contains("deleted forever"))
        .unwrap();
    assert!(!list(&screen).contains("Junked"), "{screen}");
    wait_for(|| server.subjects(TRASH).is_empty());
    quit(t);
    assert_eq!(moves(&server), Vec::<String>::new());
}

// An erase the server refuses takes the Message back, on the same
// connection: tried again, it would be refused again.
#[test]
fn a_refused_erase_brings_the_message_back() {
    let (server, home) = trashed();
    let mut t = in_trash(&server, &home);
    server.refuse(Refusal::Store);

    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| hint_line(s).contains("Backspace again"))
        .unwrap();
    t.send(Key::Backspace).unwrap();
    wait_for(|| logged(&home, "erasing in [Gmail]/Trash was refused"));
    t.wait_until(|s| list(s).contains("Junked")).unwrap();
    quit(t);
    assert!(!logged(&home, "retrying in"));
    assert_eq!(server.subjects(TRASH), ["Junked"]);
}

// A connection lost during an erase leaves it to the next connection: it
// was asked for, and nothing refused it.
#[test]
fn an_erase_cut_off_is_made_after_reconnecting() {
    let (server, home) = trashed();
    let mut t = in_trash(&server, &home);
    server.stall(Stall::Store);

    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| hint_line(s).contains("Backspace again"))
        .unwrap();
    t.send(Key::Backspace).unwrap();
    wait_for(|| !erases(&server).is_empty());
    server.fail(Outage::Offline);
    server.release();
    t.wait_until(|s| s.contains("offline")).unwrap();

    server.recover();
    wait_for(|| server.subjects(TRASH).is_empty());
    quit(t);
}

// The second press must name what the first asked about, or a move
// between them would erase a Message nobody was asked about.
#[test]
fn a_backspace_after_the_selection_moved_asks_again() {
    let (server, home) = trashed();
    server.deliver_to(TRASH, message("Frank", "Spam", "2024-01-02T09:00:00Z"));
    let mut t = ready(&server, &home, "Newest");
    show_until(&mut t, "trash", " Trash · ", "Body of Spam");

    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| hint_line(s).contains("Backspace again"))
        .unwrap();
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| s.contains("Body of Junked")).unwrap();
    t.send(Key::Backspace).unwrap();
    let screen = t
        .snapshot_after(|s| hint_line(s).contains("Backspace again"))
        .unwrap();
    assert!(list(&screen).contains("Junked"), "{screen}");
    assert!(list(&screen).contains("Spam"), "{screen}");
    quit(t);
    assert_eq!(erases(&server), Vec::<String>::new());
}

#[test]
fn a_search_match_in_another_folder_is_deleted_from_there() {
    let server = server();
    server.add_folder(
        "Work",
        &[],
        vec![message("Erin", "Budget", "2024-02-02T09:00:00Z")],
    );
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    show_until(&mut t, "work", " Work · ", "Body of Budget");
    show_until(&mut t, "inbox", " Inbox · ", "Body of Newest");

    t.send(Key::Char('/')).unwrap();
    t.send_str("budget").unwrap();
    t.wait_until(|s| s.contains("Body of Budget")).unwrap();
    t.send(Key::Enter).unwrap();
    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| !list(s).contains("Budget")).unwrap();
    wait_for(|| server.subjects(TRASH) == ["Budget"]);
    let moved = format!("UID MOVE {FIRST_UID} \"{TRASH}\"");
    wait_for(|| {
        let commands = server.commands();
        commands
            .iter()
            .skip_while(|c| **c != moved)
            .any(|c| c == "SELECT \"INBOX\"")
    });
    quit(t);
    let commands = server.commands();
    let at = |wanted: &str| commands.iter().rposition(|c| c == wanted).unwrap();
    let moved = at(&moved);
    assert!(at("SELECT \"Work\"") < moved, "{commands:#?}");
    assert!(moved < at("SELECT \"INBOX\""), "{commands:#?}");
}

// Of a match's copies, the shown Folder's wins (ADR 0010): the Delete
// goes from All Mail, not from the Inbox first in the picker.
#[test]
fn a_search_match_in_the_shown_folder_and_another_is_deleted_from_the_shown_one() {
    let server = server();
    server.add_all_mail("[Gmail]/All Mail");
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    show_until(&mut t, "all", " All Mail · ", "Body of Newest");

    t.send(Key::Char('/')).unwrap();
    t.send_str("middle").unwrap();
    t.wait_until(|s| s.contains("Body of Middle")).unwrap();
    t.send(Key::Enter).unwrap();
    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| !list(s).contains("Middle")).unwrap();
    wait_for(|| server.subjects(TRASH) == ["Middle"]);
    quit(t);
    let commands = server.commands();
    let moved = commands.iter().position(|c| c.starts_with("UID MOVE"));
    let selected = commands[..moved.unwrap()]
        .iter()
        .rfind(|c| c.starts_with("SELECT"));
    assert_eq!(
        selected.map(String::as_str),
        Some("SELECT \"[Gmail]/All Mail\""),
        "{commands:#?}"
    );
}

// Emptied elsewhere, Trash no longer has what the Undo would bring back.
#[test]
fn an_undo_after_trash_was_emptied_says_so() {
    let server = server();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    t.send(Key::Backspace).unwrap();
    wait_for(|| server.subjects(TRASH) == ["Newest"]);
    server.empty(TRASH);

    t.send(Key::Char('u')).unwrap();
    let screen = t
        .snapshot_after(|s| hint_line(s).contains("nothing to undo") && !list(s).contains("Newest"))
        .unwrap();
    assert!(list(&screen).contains("Middle"), "{screen}");
    quit(t);
    assert_eq!(server.subjects(INBOX), ["Oldest", "Middle"]);
}

// A Delete made offline waits in the Cache, across a restart, and the
// resync before it is sent does not bring the row back.
#[test]
fn a_delete_made_offline_reaches_the_server_on_the_next_run() {
    let server = server();
    let home = Home::for_server(&server);
    quit(ready(&server, &home, "Newest"));
    server.fail(Outage::Offline);

    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();
    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| !list(s).contains("Newest")).unwrap();
    quit(t);

    server.recover();
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Body of Middle")).unwrap();
    wait_for(|| server.subjects(TRASH) == ["Newest"]);
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    let screen = t.snapshot_after(|_| true).unwrap();
    quit(t);
    assert!(!list(&screen).contains("Newest"), "{screen}");
}

// An Inbox made anew while offline gives the Delete's UID to another
// Message: moving it would trash mail the user never saw.
#[test]
fn a_delete_made_offline_is_taken_back_once_the_folder_has_new_uids() {
    let server = server();
    let home = Home::for_server(&server);
    quit(ready(&server, &home, "Newest"));
    server.fail(Outage::Offline);

    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();
    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| !list(s).contains("Newest")).unwrap();
    quit(t);

    // Newest had the last UID; another Message has it now.
    let renumbered = (0..=FIRST_UID + 2)
        .map(|n| message("Zed", &format!("Mail {n}"), "2024-04-01T09:00:00Z"))
        .collect();
    server.renumber(renumbered);
    server.recover();
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Mail 103")).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    quit(t);
    assert_eq!(moves(&server), Vec::<String>::new());
    assert_eq!(server.subjects(TRASH), Vec::<String>::new());
}

// Undone before the server saw it, a Delete never reaches the server.
#[test]
fn an_undo_while_offline_takes_the_delete_back_unsent() {
    let server = server();
    let home = Home::for_server(&server);
    quit(ready(&server, &home, "Newest"));
    server.fail(Outage::Offline);

    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();
    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| !list(s).contains("Newest")).unwrap();
    // Offline no count comes from the server: the Folder's total follows the
    // Delete and its Undo at once.
    wait_picked(&mut t, "Inbox 2");
    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| list(s).contains("Newest")).unwrap();
    wait_picked(&mut t, "Inbox 3");
    quit(t);

    server.recover();
    quit(ready(&server, &home, "Newest"));
    assert_eq!(moves(&server), Vec::<String>::new());
    assert_eq!(server.subjects(INBOX).len(), 3);
}

#[test]
fn without_move_a_copy_flag_and_expunge_stand_in() {
    let server = server();
    server.without_move();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");

    t.send(Key::Backspace).unwrap();
    wait_for(|| server.subjects(TRASH) == ["Newest"]);
    wait_for(|| server.subjects(INBOX).len() == 2);
    quit(t);
    let uid = FIRST_UID + 2;
    let commands = server.commands();
    let at = |wanted: &str| commands.iter().position(|c| c == wanted).unwrap();
    let copy = at(&format!("UID COPY {uid} \"{TRASH}\""));
    let flag = at(&format!("UID STORE {uid} +FLAGS.SILENT (\\Deleted)"));
    assert!(
        copy < flag && flag < at(&format!("UID EXPUNGE {uid}")),
        "{commands:#?}"
    );
}

#[test]
fn without_a_trash_folder_the_delete_is_taken_back() {
    let server = FakeImap::start(vec![
        message("Alice", "Oldest", "2024-03-01T09:00:00Z"),
        message("Carol", "Newest", "2024-03-03T09:00:00Z"),
    ]);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");

    t.send(Key::Backspace).unwrap();
    let screen = t
        .snapshot_after(|s| hint_line(s).contains("no Trash Folder") && list(s).contains("Newest"))
        .unwrap();
    quit(t);
    assert!(moves(&server).is_empty(), "{screen}");
}

/// Where each Delete the Cache holds stands, by id.
fn moved(home: &Home) -> Vec<&'static str> {
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    let mut statement = cache
        .prepare("SELECT want_away, at_away, at_uid IS uid FROM moved ORDER BY id")
        .unwrap();
    let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)));
    rows.unwrap()
        .map(|row| match row.unwrap() {
            (true, false, _) => "queued",
            (true, true, _) => "in Trash",
            (false, true, _) => "queued back",
            (false, false, true) => "undone unsent",
            (false, false, false) => "back under a new UID",
        })
        .collect()
}

// Between an Undo and the resync after it, the restored row still has the
// UID the Message had before; a Delete then must move it by its new one.
#[test]
fn a_delete_right_after_an_undo_reaches_the_restored_message() {
    let server = server();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    t.send(Key::Backspace).unwrap();
    wait_for(|| moved(&home) == ["in Trash"]);
    server.stall(Stall::Fetch);

    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| list(s).contains("Newest")).unwrap();
    wait_for(|| moved(&home) == ["back under a new UID"]);
    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| !list(s).contains("Newest")).unwrap();
    let before = idles(&server);
    server.release();

    wait_for(|| server.subjects(TRASH) == ["Newest"]);
    wait_for(|| idles(&server) > before);
    let screen = t.snapshot_after(|_| true).unwrap();
    quit(t);
    assert_eq!(server.subjects(INBOX), ["Oldest", "Middle"], "{screen}");
    assert!(!list(&screen).contains("Newest"), "{screen}");
}

// The server's EXPUNGE of a move undone meanwhile must not take the row
// the Undo put back.
#[test]
fn an_undo_while_the_move_is_under_way_keeps_the_row() {
    let server = server();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    server.stall(Stall::Move);
    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| !list(s).contains("Newest")).unwrap();
    wait_for(|| server.commands().iter().any(|c| c.starts_with("UID MOVE")));

    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| list(s).contains("Newest")).unwrap();
    server.release();
    wait_for(|| moved(&home).is_empty() && server.subjects(INBOX).len() == 3);
    std::thread::sleep(Duration::from_millis(300));
    let screen = t.snapshot_after(|_| true).unwrap();
    quit(t);
    assert!(list(&screen).contains("Newest"), "{screen}");
    assert_eq!(server.subjects(TRASH), Vec::<String>::new());
}

// A Delete before the server made the Undo takes the Undo back: nothing
// goes to the server, and the Message stays in Trash.
#[test]
fn a_delete_before_the_undo_is_sent_keeps_the_message_in_trash() {
    let server = server();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    t.send(Key::Backspace).unwrap();
    wait_for(|| moved(&home) == ["in Trash"]);
    server.fail(Outage::Offline);
    // The outage may come before the connection idles again after the move.
    let before = idles(&server);

    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| list(s).contains("Newest")).unwrap();
    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| !list(s).contains("Newest")).unwrap();
    server.recover();
    wait_for(|| idles(&server) > before);
    quit(t);
    assert_eq!(server.subjects(TRASH), ["Newest"]);
    assert_eq!(moves(&server).len(), 1, "{:#?}", moves(&server));
}

// A Delete while the Undo's move is under way sends the Message back to
// Trash by the UID the server gave it, once that move is answered.
#[test]
fn a_delete_while_the_undo_is_under_way_follows_it_to_trash() {
    let server = server();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    t.send(Key::Backspace).unwrap();
    wait_for(|| moved(&home) == ["in Trash"]);
    server.stall(Stall::Move);

    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| list(s).contains("Newest")).unwrap();
    wait_for(|| moves(&server).len() == 2);
    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| !list(s).contains("Newest")).unwrap();
    server.release();

    wait_for(|| moves(&server).len() == 3 && server.subjects(TRASH) == ["Newest"]);
    let screen = t.snapshot_after(|_| true).unwrap();
    quit(t);
    assert_eq!(server.subjects(INBOX), ["Oldest", "Middle"], "{screen}");
    assert!(!list(&screen).contains("Newest"), "{screen}");
}

fn logged(home: &Home, text: &str) -> bool {
    std::fs::read_to_string(home.log_path()).is_ok_and(|log| log.contains(text))
}

// The Folder the Delete came from went: the Undo's refused move leaves the
// Message in Trash, and nothing came back.
#[test]
fn an_undo_the_server_refuses_says_so() {
    let server = server();
    server.add_folder(
        "Work",
        &[],
        vec![message("Erin", "Standup", "2024-02-02T09:00:00Z")],
    );
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    show_until(&mut t, "work", " Work · ", "Body of Standup");
    t.send(Key::Backspace).unwrap();
    wait_for(|| server.subjects(TRASH) == ["Standup"]);
    show_until(&mut t, "inbox", " Inbox · ", "Body of Newest");
    server.remove_folder("Work");

    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| hint_line(s).contains("nothing to undo"))
        .unwrap();
    quit(t);
    assert_eq!(server.subjects(TRASH), ["Standup"]);
}

// An Undo pressed while the Delete was under way wants the Message where it
// was; the server refusing the Delete leaves it there, so nothing failed.
#[test]
fn a_refused_delete_undone_meanwhile_stays_and_says_nothing() {
    let server = server();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    server.stall(Stall::Move);
    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| !list(s).contains("Newest")).unwrap();
    wait_for(|| !moves(&server).is_empty());
    server.remove_folder(TRASH);

    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| list(s).contains("Newest")).unwrap();
    server.release();
    wait_for(|| logged(&home, "moving out of INBOX was refused"));
    wait_for(|| moved(&home).is_empty());
    let screen = t.wait_stable(Duration::from_millis(300)).unwrap();
    quit(t);
    assert!(list(&screen).contains("Newest"), "{screen}");
    assert!(!hint_line(&screen).contains("nothing to undo"), "{screen}");
    assert_eq!(server.subjects(INBOX), ["Oldest", "Middle", "Newest"]);
}

/// Trash holding "Newest", deleted by hand, then made anew under UIDs that
/// give its own to another Message.
fn renumbered_trash(server: &FakeImap) {
    let strangers =
        (1..=FIRST_UID).map(|n| message("Zed", &format!("Stranger {n}"), "2024-04-01T09:00:00Z"));
    server.renumber_folder(TRASH, strangers.collect());
}

fn log_says(home: &Home, text: &str) -> bool {
    std::fs::read_to_string(home.log_path()).is_ok_and(|log| log.contains(text))
}

/// Newest deleted, and Trash renumbered and cached anew since, which the
/// fetch connection does by itself.
fn deleted_before_trash_was_renumbered(server: &FakeImap, home: &Home) -> Terminal {
    server.without_gmail();
    let mut t = ready(server, home, "Newest");
    server.stall(Stall::Index);
    wait_for(|| server.commands().iter().any(|c| c.contains("<0.32768>")));
    t.send(Key::Backspace).unwrap();
    wait_for(|| server.subjects(TRASH) == ["Newest"]);
    wait_for(|| rows_in_trash(home) == 1);

    // The body pass, due in Trash next, finds it.
    renumbered_trash(server);
    server.release();
    wait_for(|| log_says(home, "UIDVALIDITY of [Gmail]/Trash changed"));
    wait_for(|| rows_in_trash(home) > 1);
    t
}

// The UID the Delete got in Trash is a stranger's once Trash is renumbered:
// the Undo must not move it.
#[test]
fn an_undo_after_trash_was_renumbered_moves_no_other_message() {
    let server = server();
    let home = Home::for_server(&server);
    let mut t = deleted_before_trash_was_renumbered(&server, &home);
    server.clear_commands();
    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| hint_line(s).contains("nothing to undo"))
        .unwrap();
    quit(t);
    assert_eq!(moves(&server), Vec::<String>::new());
    assert_eq!(server.subjects(INBOX), ["Oldest", "Middle"]);
}

// The Cache knows it already: the Undo says so offline too, and does not
// put back a row the server would take out again.
#[test]
fn an_undo_after_trash_was_renumbered_is_refused_offline_too() {
    let server = server();
    let home = Home::for_server(&server);
    let mut t = deleted_before_trash_was_renumbered(&server, &home);
    server.fail(Outage::Offline);
    t.send(Key::Char('u')).unwrap();
    let screen = t
        .snapshot_after(|s| hint_line(s).contains("nothing to undo"))
        .unwrap();
    assert!(!list(&screen).contains("Newest"), "{screen}");
    quit(t);
}

/// The Inbox made anew without "Newest", under UIDs that give its old one to
/// a stranger.
fn renumbered_inbox(server: &FakeImap) {
    let strangers = (1..=FIRST_UID + 2)
        .map(|n| message("Zed", &format!("Stranger {n}"), "2024-02-01T09:00:00Z"));
    server.renumber_folder(INBOX, strangers.collect());
}

// The UID Trash gave still names the Message, whatever became of the Inbox;
// the one it had there is a stranger's, whose row must stay.
#[test]
fn an_undo_reaches_back_into_an_inbox_renumbered_since() {
    let server = server();
    server.without_gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    t.send(Key::Backspace).unwrap();
    wait_for(|| server.subjects(TRASH) == ["Newest"]);
    wait_for(|| rows_in_trash(&home) == 1);

    server.fail(Outage::Offline);
    renumbered_inbox(&server);
    server.recover();
    wait_for(|| rows_in_inbox(&home) == server.listing(INBOX));
    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| hint_line(s).contains("restored")).unwrap();
    wait_for(|| server.subjects(INBOX).iter().any(|s| s == "Newest"));
    wait_for(|| rows_in_inbox(&home) == server.listing(INBOX));
    assert_eq!(server.subjects(TRASH), Vec::<String>::new());
    quit(t);
}

fn rows_in_inbox(home: &Home) -> Vec<(u32, String)> {
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    let mut rows = cache
        .prepare("SELECT uid, subject FROM message WHERE mailbox = 'INBOX' ORDER BY uid")
        .unwrap();
    let rows = rows.query_map([], |row| Ok((row.get(0)?, row.get(1)?)));
    rows.unwrap().map(Result::unwrap).collect()
}

fn rows_in_trash(home: &Home) -> i64 {
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    let rows = "SELECT count(*) FROM message WHERE mailbox = '[Gmail]/Trash'";
    cache.query_row(rows, [], |row| row.get(0)).unwrap()
}
