//! Mark Read after a Dwell, at once on entering Reading, and Mark Unread
//! with `U`, through the fake server's `UID STORE`.

use crate::support;

use std::time::Duration;

use support::{
    escape,
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage, INBOX, Outage, Refusal, Stall},
    home::Home,
    picker::{picker, show_until},
    postal, quit, wait_for,
};
use termlens::{Key, Screen, Terminal};

const READ: &str = "+FLAGS.SILENT (\\Seen)";
const UNREAD: &str = "-FLAGS.SILENT (\\Seen)";

fn message(sender: &'static str, subject: &str, date: &str) -> FakeMessage {
    FakeMessage::new(sender, subject, date).body(FakeBody::plain(&format!("Body of {subject}")))
}

/// The `UID STORE` commands sent, in order.
fn stores(server: &FakeImap) -> Vec<String> {
    server
        .commands()
        .into_iter()
        .filter(|c| c.starts_with("UID STORE"))
        .collect()
}

/// Whether the card naming `sender` shows the Unread marker; `None` when
/// no card on screen names it.
fn card(screen: &Screen, sender: &str) -> Option<bool> {
    let row = support::card::row_of(screen, sender)?;
    Some(support::card::unread(screen, row))
}

/// Started on the newest Message's Preview, with the sync idling.
fn ready(server: &FakeImap, home: &Home, newest: &str) -> Terminal {
    let mut t = postal(home);
    t.wait_until(|s| s.contains(&format!("Body of {newest}")))
        .unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    t
}

#[test]
fn a_dwell_on_an_unread_thread_marks_it_read() {
    let server = FakeImap::start(vec![
        message("Alice", "Older", "2024-03-01T09:00:00Z"),
        message("Carol", "Newest", "2024-03-02T09:00:00Z").unread(),
    ]);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");

    let screen = t
        .snapshot_after(|s| card(s, "Carol") == Some(false))
        .unwrap();
    wait_for(|| server.seen(INBOX, FIRST_UID + 1));
    quit(t);
    assert_eq!(
        stores(&server),
        [format!("UID STORE {} {READ}", FIRST_UID + 1)],
        "{screen}"
    );
}

// The Folder Picker over the Preview holds the Dwell: the Message is
// marked once the picker closes, not while it covers the body.
#[test]
fn no_dwell_runs_under_the_folder_picker() {
    let server = FakeImap::start(vec![
        message("Alice", "Older", "2024-03-01T09:00:00Z"),
        message("Carol", "Newest", "2024-03-02T09:00:00Z").unread(),
    ]);
    server.stall(Stall::Body);
    let home = Home::for_server(&server);
    let mut t = home
        .terminal()
        .size(120, 30)
        .env("POSTAL_DWELL", "0.2")
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Newest") && s.contains("Loading"))
        .unwrap();
    t.send(Key::Char('f')).unwrap();
    t.wait_until(|s| !picker(s).is_empty()).unwrap();
    server.release();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    std::thread::sleep(Duration::from_secs(1));
    assert!(stores(&server).is_empty(), "{:?}", stores(&server));

    t.send(Key::Esc).unwrap();
    wait_for(|| server.seen(INBOX, FIRST_UID + 1));
    quit(t);
}

// Settings covers no body: the Dwell under it goes on.
#[test]
fn a_dwell_runs_under_settings() {
    let server = FakeImap::start(vec![
        message("Alice", "Older", "2024-03-01T09:00:00Z"),
        message("Carol", "Newest", "2024-03-02T09:00:00Z").unread(),
    ]);
    server.stall(Stall::Body);
    let home = Home::for_server(&server);
    let mut t = home
        .terminal()
        .size(120, 30)
        .env("POSTAL_DWELL", "0.2")
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Newest") && s.contains("Loading"))
        .unwrap();
    t.send(Key::Char(',')).unwrap();
    t.wait_until(|s| s.contains(" Settings ")).unwrap();
    server.release();
    wait_for(|| server.seen(INBOX, FIRST_UID + 1));
    t.send(Key::Esc).unwrap();
    quit(t);
}

// Another client's change the server sends with the answer to a Mark Read
// was dropped, and IDLE never sent it again: the row kept its old flag.
#[test]
fn a_flag_change_sent_with_a_stores_answer_is_taken_in() {
    let server = FakeImap::start(vec![
        message("Alice", "Older", "2024-03-01T09:00:00Z"),
        message("Carol", "Newest", "2024-03-02T09:00:00Z").unread(),
    ]);
    let home = Home::for_server(&server);
    server.stall(Stall::Store);
    let mut t = ready(&server, &home, "Newest");
    wait_for(|| !stores(&server).is_empty());
    server.set_seen(FIRST_UID, false);
    server.release();

    t.wait_until(|s| card(s, "Alice") == Some(true)).unwrap();
    quit(t);
}

// Moving through the list must not read every row it passes.
#[test]
fn scrolling_past_an_unread_thread_leaves_it_unread() {
    let server = FakeImap::start(vec![
        message("Alice", "Oldest", "2024-03-01T09:00:00Z").unread(),
        message("Bob", "Passed", "2024-03-02T09:00:00Z").unread(),
        message("Carol", "Newest", "2024-03-03T09:00:00Z"),
    ]);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    t.send(Key::Char('j')).unwrap();
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| s.contains("Body of Oldest")).unwrap();

    // A Dwell begun on the row passed would have ended first.
    wait_for(|| server.seen(INBOX, FIRST_UID));
    let screen = t.snapshot_after(|_| true).unwrap();
    quit(t);
    assert_eq!(card(&screen, "Bob"), Some(true), "{screen}");
    assert_eq!(
        stores(&server),
        [format!("UID STORE {FIRST_UID} {READ}")],
        "{screen}"
    );
    assert!(!server.seen(INBOX, FIRST_UID + 1));
}

#[test]
fn entering_reading_marks_every_unread_message_of_the_thread_read() {
    let server = FakeImap::start(vec![
        message("Alice", "Plans", "2024-03-01T09:00:00Z")
            .in_thread(0)
            .unread(),
        message("Bob", "Re: Plans", "2024-03-02T09:00:00Z")
            .in_thread(0)
            .unread(),
        message("Carol", "Elsewhere", "2024-03-01T08:00:00Z").unread(),
    ]);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Re: Plans");
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.row_text(0).contains(" 1/2 ")).unwrap();

    wait_for(|| server.seen(INBOX, FIRST_UID) && server.seen(INBOX, FIRST_UID + 1));
    quit(t);
    assert_eq!(
        stores(&server),
        [format!("UID STORE {},{} {READ}", FIRST_UID, FIRST_UID + 1)]
    );
    assert!(!server.seen(INBOX, FIRST_UID + 2));
}

// `U` undoes a Dwell's Mark Read, and the Dwell must not take it back
// until the selection leaves the Thread and comes back.
#[test]
fn mark_unread_holds_until_the_selection_comes_back() {
    let server = FakeImap::start(vec![
        message("Alice", "Older", "2024-03-01T09:00:00Z"),
        message("Carol", "Newest", "2024-03-02T09:00:00Z").unread(),
    ]);
    let home = Home::for_server(&server);
    let t = home.terminal().size(120, 30).env("POSTAL_DWELL", "0.2");
    let mut t = t.spawn(env!("CARGO_BIN_EXE_postal")).unwrap();
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();
    wait_for(|| server.seen(INBOX, FIRST_UID + 1));

    t.send(Key::Char('U')).unwrap();
    let screen = t
        .snapshot_after(|s| card(s, "Carol") == Some(true) && s.contains("marked Unread"))
        .unwrap();
    wait_for(|| !server.seen(INBOX, FIRST_UID + 1));
    // Twice the Dwell set above.
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(stores(&server).len(), 2, "{screen}");
    assert!(!server.seen(INBOX, FIRST_UID + 1));

    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| s.contains("Body of Older")).unwrap();
    t.send(Key::Char('k')).unwrap();
    t.wait_until(|s| card(s, "Carol") == Some(false)).unwrap();
    wait_for(|| server.seen(INBOX, FIRST_UID + 1));
    quit(t);
    let uid = FIRST_UID + 1;
    assert_eq!(
        stores(&server),
        [
            format!("UID STORE {uid} {READ}"),
            format!("UID STORE {uid} {UNREAD}"),
            format!("UID STORE {uid} {READ}"),
        ]
    );
}

#[test]
fn a_search_match_in_another_folder_is_marked_there() {
    let server = FakeImap::start(vec![message("Alice", "Hello", "2024-03-01T09:00:00Z")]);
    server.add_folder(
        "Work",
        &[],
        vec![
            message("Dana", "Budget", "2024-02-01T09:00:00Z").unread(),
            message("Erin", "Standup", "2024-02-02T09:00:00Z"),
        ],
    );
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Hello");
    show_until(&mut t, "work", " Work · ", "Body of Standup");
    show_until(&mut t, "inbox", " Inbox · ", "Body of Hello");

    t.send(Key::Char('/')).unwrap();
    t.send_str("budget").unwrap();
    t.wait_until(|s| s.contains("Body of Budget")).unwrap();
    wait_for(|| server.seen("Work", FIRST_UID));
    // The way back to the Inbox follows the mark; quitting first would race it.
    let stored = format!("UID STORE {FIRST_UID} {READ}");
    wait_for(|| {
        let commands = server.commands();
        let store = commands.iter().rposition(|c| *c == stored);
        store.is_some_and(|at| commands[at..].iter().any(|c| c == "SELECT \"INBOX\""))
    });
    quit(t);

    let commands = server.commands();
    let at = |wanted: &str| commands.iter().rposition(|c| c == wanted).unwrap();
    let store = at(&stored);
    assert!(at("SELECT \"Work\"") < store, "{commands:#?}");
    assert!(store < at("SELECT \"INBOX\""), "{commands:#?}");
}

// What the server announces of another Folder while a mark is stored there
// must not be read against the shown one, selected again after it.
#[test]
fn an_expunge_in_another_folder_leaves_the_shown_one_alone() {
    let server = FakeImap::start(vec![
        message("Alice", "Oldest", "2024-03-01T09:00:00Z"),
        message("Bob", "Middle", "2024-03-02T09:00:00Z"),
        message("Carol", "Unread", "2024-03-03T09:00:00Z").unread(),
        message("Dave", "Newest", "2024-03-04T09:00:00Z"),
    ]);
    // Ahead of INBOX by name, so its marks are stored first.
    server.add_folder(
        "Archive",
        &[],
        vec![
            message("Dana", "Budget", "2024-02-01T09:00:00Z").unread(),
            message("Erin", "Standup", "2024-02-02T09:00:00Z"),
        ],
    );
    server.add_folder("Trash", &["\\Trash"], Vec::new());
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    show_until(&mut t, "archive", " Archive · ", "Body of Standup");
    show_until(&mut t, "inbox", " Inbox · ", "Body of Newest");

    // Both marks wait behind a held Delete, to go out in one pass.
    server.stall(Stall::Move);
    t.send(Key::Backspace).unwrap();
    wait_for(|| server.commands().iter().any(|c| c.starts_with("UID MOVE")));
    t.wait_until(|s| card(s, "Carol") == Some(false)).unwrap();
    t.send(Key::Char('/')).unwrap();
    t.send_str("budget").unwrap();
    t.wait_until(|s| card(s, "Dana") == Some(false)).unwrap();
    escape(&mut t, |s| s.contains("Body of Unread"));

    server.clear_commands();
    server.stall(Stall::Store);
    wait_for(|| server.commands().iter().any(|c| c.starts_with("UID STORE")));
    server.empty("Archive");
    server.release();
    wait_for(|| server.seen(INBOX, FIRST_UID + 2));
    // Idling again once the shown Folder is read anew after the pass.
    wait_for(|| {
        let commands = server.commands();
        let last = |f: fn(&String) -> bool| commands.iter().rposition(f);
        last(|c| c == "IDLE") > last(|c| c.starts_with("UID STORE"))
    });
    let screen = t.snapshot_after(|_| true).unwrap();
    quit(t);
    assert!(
        screen.contains("Oldest") && screen.contains("Middle"),
        "{screen}"
    );
}

// A mark the server took leaves the queue: sent again on the next run, it
// would undo what another client changed since.
#[test]
fn a_mark_the_server_took_is_not_sent_again() {
    let server = FakeImap::start(vec![
        message("Alice", "Older", "2024-03-01T09:00:00Z"),
        message("Carol", "Newest", "2024-03-02T09:00:00Z"),
    ]);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    t.send(Key::Char('U')).unwrap();
    wait_for(|| !server.seen(INBOX, FIRST_UID + 1));
    // The server takes the STORE before the client drops it from the queue.
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    let queued = || -> i64 {
        let sql = "SELECT count(*) FROM flag_change";
        cache.query_row(sql, [], |row| row.get(0)).unwrap()
    };
    wait_for(|| queued() == 0);
    quit(t);
    server.set_seen(FIRST_UID + 1, true);

    let mut t = ready(&server, &home, "Newest");
    t.wait_until(|s| card(s, "Carol") == Some(false)).unwrap();
    quit(t);
    assert_eq!(
        stores(&server),
        [format!("UID STORE {} {UNREAD}", FIRST_UID + 1)]
    );
    assert!(server.seen(INBOX, FIRST_UID + 1));
}

// A mark the server refuses is dropped: sent again, it would be refused
// again, on a new connection each time.
#[test]
fn a_refused_mark_is_dropped_on_the_same_connection() {
    let server = FakeImap::start(vec![
        message("Alice", "Older", "2024-03-01T09:00:00Z"),
        message("Carol", "Newest", "2024-03-02T09:00:00Z"),
    ]);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    server.refuse(Refusal::Store);
    t.send(Key::Char('U')).unwrap();
    let logged = || std::fs::read_to_string(home.log_path()).unwrap();
    wait_for(|| logged().contains("storing flags in INBOX was refused"));
    wait_for(|| server.commands().iter().filter(|c| *c == "IDLE").count() > 1);
    quit(t);
    let log = logged();
    assert!(!log.contains("retrying in"), "{log}");
    assert_eq!(stores(&server).len(), 1);
}

// A connection lost while a mark is stored leaves it queued, for the next
// connection to send.
#[test]
fn a_mark_cut_off_is_sent_again_after_reconnecting() {
    let server = FakeImap::start(vec![
        message("Alice", "Older", "2024-03-01T09:00:00Z"),
        message("Carol", "Newest", "2024-03-02T09:00:00Z"),
    ]);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    server.stall(Stall::Store);
    t.send(Key::Char('U')).unwrap();
    wait_for(|| !stores(&server).is_empty());
    server.fail(Outage::Offline);
    server.release();
    t.wait_until(|s| s.contains("offline")).unwrap();
    assert!(server.seen(INBOX, FIRST_UID + 1));

    server.recover();
    wait_for(|| !server.seen(INBOX, FIRST_UID + 1));
    quit(t);
}

// A mark made offline waits in the Cache, across a restart, and the resync
// after it does not put the server's older flag back.
#[test]
fn a_mark_made_offline_reaches_the_server_on_the_next_run() {
    let server = FakeImap::start(vec![
        message("Alice", "Older", "2024-03-01T09:00:00Z"),
        message("Carol", "Newest", "2024-03-02T09:00:00Z"),
    ]);
    let home = Home::for_server(&server);
    quit(ready(&server, &home, "Newest"));
    server.set_seen(FIRST_UID + 1, false);
    server.fail(Outage::Offline);

    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();
    t.wait_until(|s| card(s, "Carol") == Some(false)).unwrap();
    quit(t);
    assert_eq!(stores(&server), Vec::<String>::new());

    server.recover();
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();
    wait_for(|| server.seen(INBOX, FIRST_UID + 1));
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    let screen = t.snapshot_after(|_| true).unwrap();
    quit(t);
    assert_eq!(card(&screen, "Carol"), Some(false), "{screen}");
}

// An Inbox made anew while offline gives the mark's UID to another
// Message: storing it would mark mail the user never saw.
#[test]
fn a_mark_made_offline_is_dropped_once_the_folder_has_new_uids() {
    let server = FakeImap::start(vec![
        message("Alice", "Older", "2024-03-01T09:00:00Z"),
        message("Carol", "Newest", "2024-03-02T09:00:00Z"),
    ]);
    let home = Home::for_server(&server);
    quit(ready(&server, &home, "Newest"));
    server.fail(Outage::Offline);

    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();
    t.send(Key::Char('U')).unwrap();
    t.wait_until(|s| card(s, "Carol") == Some(true)).unwrap();
    quit(t);

    // The marked UID goes to the oldest Message, which no Dwell reaches.
    let mut renumbered: Vec<_> = (1..=FIRST_UID)
        .map(|n| message("Zed", &format!("Mail {n}"), "2024-04-01T09:00:00Z"))
        .collect();
    renumbered.push(message("Yan", "Stranger", "2020-01-01T09:00:00Z"));
    server.renumber(renumbered);
    server.recover();
    let mut t = postal(&home);
    t.wait_until(|s| s.contains(&format!("Mail {FIRST_UID}")))
        .unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    quit(t);
    let marked = format!("UID STORE {} ", FIRST_UID + 1);
    assert!(
        !stores(&server).iter().any(|c| c.starts_with(&marked)),
        "{:#?}",
        stores(&server)
    );
    assert!(server.seen(INBOX, FIRST_UID + 1));
}

// The queue is read once, then sent a Folder at a time: the fetch connection
// may cache a later one anew meanwhile, and its mark names a stranger.
#[test]
fn a_mark_waiting_its_turn_is_dropped_once_its_folder_is_refetched() {
    let server = FakeImap::start(vec![message("Alice", "Hello", "2024-03-02T09:00:00Z")]);
    server.without_gmail();
    let plans = |subject| message("Bob", subject, "2024-03-01T09:00:00Z");
    server.add_folder("Projects", &[], vec![plans("First"), plans("Second")]);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Hello");
    show_until(&mut t, "projects", "Projects", "Body of");
    quit(t);

    // Queued as by an earlier run that never reached the server.
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    let (first, second) = (FIRST_UID, FIRST_UID + 1);
    cache
        .execute_batch(&format!(
            "INSERT INTO flag_change (account, mailbox, uid, flag, added)
             SELECT account, mailbox, uid, '\\Seen', 0 FROM message
             WHERE (mailbox, uid) IN (VALUES ('INBOX', {first}), ('Projects', {second}))"
        ))
        .unwrap();
    drop(cache);

    let strangers = (0..=second).map(|n| plans(if n % 2 == 0 { "Zed" } else { "Yan" }));
    server.renumber_folder("Projects", strangers.collect());
    server.clear_commands();
    server.stall(Stall::Store);
    let t = postal(&home);
    wait_for(|| stores(&server) == [format!("UID STORE {first} {UNREAD}")]);
    let log = || std::fs::read_to_string(home.log_path()).unwrap();
    wait_for(|| log().contains("UIDVALIDITY of Projects changed"));
    wait_for(|| log().contains("fetched the newest 100 Messages"));
    server.release();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    quit(t);
    let marked = format!("UID STORE {second} ");
    assert!(
        !stores(&server).iter().any(|c| c.starts_with(&marked)),
        "{:#?}",
        stores(&server)
    );
}
