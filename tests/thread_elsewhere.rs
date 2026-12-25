//! Reading a Gmail Thread finds its Messages in other Folders through All
//! Mail, by `X-GM-THRID`, and adds them to the stack and to the row's count.

use crate::support;

use std::{thread, time::Duration};

use support::{
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage, Outage, Refusal, Stall},
    home::Home,
    picker::show_until,
    quit, wait_for,
};
use termlens::{Key, Screen, Terminal};

fn postal(home: &Home) -> Terminal {
    home.terminal()
        .size(100, 20)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

/// "Count me in", then more lines than one screen holds.
fn long_body() -> FakeBody {
    let lines: Vec<String> = (1..=40).map(|n| format!("Line {n:02}")).collect();
    FakeBody::plain(&format!("Count me in\r\n{}", lines.join("\r\n")))
}

fn message(sender: &'static str, (subject, body): (&str, &str), date: &str) -> FakeMessage {
    FakeMessage::new(sender, subject, date).body(FakeBody::plain(body))
}

/// Thread 0: the Account asks in Sent, Bob answers in the Inbox, and Eve's
/// reply lies in Trash. Carol's lone Message sits in the Inbox beside it.
fn gmail() -> FakeImap {
    gmail_sending(FakeBody::plain("The coast?"))
}

/// As `gmail`, the Account's Message in Sent of `body`.
fn gmail_sending(body: FakeBody) -> FakeImap {
    let server = FakeImap::start(vec![
        message("Carol", ("Newsletter", "This week"), "2024-03-01T08:00:00Z"),
        FakeMessage::new("Bob", "Re: Trip plans", "2024-03-03T09:00:00Z")
            .body(long_body())
            .in_thread(0),
    ]);
    server.add_folder(
        "[Gmail]/Sent Mail",
        &["\\Sent"],
        vec![
            FakeMessage::new("Me", "Trip plans", "2024-03-02T09:00:00Z")
                .body(body)
                .in_thread(0)
                .sent_by_me(),
        ],
    );
    server.add_folder(
        "[Gmail]/Trash",
        &["\\Trash"],
        vec![
            message(
                "Eve",
                ("Re: Trip plans", "Binned reply"),
                "2024-03-02T12:00:00Z",
            )
            .in_thread(0),
        ],
    );
    server.add_all_mail("[Gmail]/All Mail");
    server
}

fn idles(server: &FakeImap) -> usize {
    server.commands().iter().filter(|c| *c == "IDLE").count()
}

/// Started, with the Inbox shown and the sync idling.
fn ready(server: &FakeImap, home: &Home) -> Terminal {
    let mut t = postal(home);
    t.wait_until(|s| s.contains("Count me in")).unwrap();
    wait_for(|| idles(server) > 0);
    t
}

fn reading(screen: &Screen) -> bool {
    !screen.contains(" Inbox ") && screen.contains("From    Bob")
}

fn row_of(screen: &Screen, text: &str) -> Option<u16> {
    (0..screen.rows()).find(|&row| screen.row_text(row).contains(text))
}

fn searched_thread(server: &FakeImap) -> bool {
    server
        .commands()
        .iter()
        .any(|c| c.starts_with("UID SEARCH X-GM-THRID"))
}

fn idles_after_the_thread(server: &FakeImap) -> bool {
    let commands = server.commands();
    let last = |wanted: &str| commands.iter().rposition(|c| c.starts_with(wanted));
    last("IDLE") > last("UID SEARCH X-GM-THRID")
}

// The reply sent from the Account lives in Sent alone, yet belongs to the
// conversation: it joins above Bob without moving him, and the row counts it.
#[test]
fn a_reply_in_sent_joins_the_stack_and_the_count() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    let screen = t.snapshot_after(|_| true).unwrap();
    assert!(!screen.contains("Bob (2)"), "{screen}");

    // Held until Reading shows Bob alone.
    server.stall(Stall::Body);
    t.send(Key::Enter).unwrap();
    let before = t.snapshot_after(reading).unwrap();
    assert!(before.row_text(0).contains(" 1/1 "), "{before}");
    t.send(Key::Char('j')).unwrap();
    t.send(Key::Char('j')).unwrap();
    let scrolled = t
        .snapshot_after(|s| !s.contains("Line 01") && s.contains("Line 05"))
        .unwrap();
    let line = row_of(&scrolled, "Line 05");
    server.release();

    let grown = t
        .snapshot_after(|s| s.row_text(0).contains(" 2/2 "))
        .unwrap();
    assert_eq!(row_of(&grown, "Line 05"), line, "{grown}");

    t.send(Key::Char('g')).unwrap();
    let top = t.snapshot_after(|s| s.contains("The coast?")).unwrap();
    let me = row_of(&top, "The coast?").unwrap();
    assert!(top.row_text(me).contains("me"), "{top}");
    assert!(!top.contains("Binned reply"), "{top}");

    t.send(Key::Char('q')).unwrap();
    let list = t.snapshot_after(|s| s.contains(" Inbox ")).unwrap();
    assert!(list.contains("Bob (2)"), "{list}");
    assert!(!list.contains("Binned reply"), "{list}");
    quit(t);
}

// The sync connection is the one that idles: the search runs between two
// IDLEs, and the next one watches the Inbox again, so new mail still shows.
#[test]
fn idle_resumes_on_the_shown_folder_after_the_thread_is_fetched() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    server.clear_commands();

    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.row_text(0).contains(" 2/2 ")).unwrap();
    wait_for(|| idles(&server) > 0);
    let commands = server.commands();
    let at = |wanted: &dyn Fn(&str) -> bool| commands.iter().position(|c| wanted(c));
    let all_mail = at(&|c| c == "EXAMINE \"[Gmail]/All Mail\"").unwrap();
    let search = at(&|c| c.starts_with("UID SEARCH X-GM-THRID")).unwrap();
    let inbox = commands
        .iter()
        .rposition(|c| c == "SELECT \"INBOX\"")
        .unwrap();
    let idle = commands.iter().rposition(|c| c == "IDLE").unwrap();
    assert!(
        all_mail < search && search < inbox && inbox < idle,
        "{commands:#?}"
    );

    server.deliver(message("Dan", ("Lunch", "Noon?"), "2024-03-04T09:00:00Z"));
    t.send(Key::Char('q')).unwrap();
    t.wait_until(|s| s.contains(" Inbox ") && s.contains("Noon?"))
        .unwrap();
    quit(t);
}

// A Thread All Mail refuses to fetch is read from the shown Folder alone,
// on the same connection: fetched again, it would be refused again.
#[test]
fn a_refused_thread_reads_the_shown_folder_alone() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    server.refuse(Refusal::FetchIn("[Gmail]/All Mail"));

    t.send(Key::Enter).unwrap();
    t.wait_until(reading).unwrap();
    let logged = || std::fs::read_to_string(home.log_path()).unwrap();
    wait_for(|| logged().contains("fetching Thread"));
    wait_for(|| idles(&server) > 1);
    let screen = t.snapshot_after(|_| true).unwrap();
    quit(t);
    assert!(screen.row_text(0).contains(" 1/1 "), "{screen}");
    let log = logged();
    assert!(log.contains("was refused"), "{log}");
    assert!(!log.contains("retrying in"), "{log}");
}

// Without a connection, Reading shows what the Cache holds of the shown
// Folder and does not wait on the server.
#[test]
fn offline_reading_shows_the_folders_messages_only() {
    let server = gmail();
    let home = Home::for_server(&server);
    quit(ready(&server, &home));

    server.fail(Outage::Offline);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Count me in") && s.contains("offline"))
        .unwrap();
    t.send(Key::Enter).unwrap();
    let screen = t.snapshot_after(reading).unwrap();
    assert!(screen.row_text(0).contains(" 1/1 "), "{screen}");
    assert!(!screen.contains("The coast?"), "{screen}");
    quit(t);
}

// Gmail keeps Trash out of All Mail, where the search looks: what it found
// there would join a conversation the user threw this Message out of.
#[test]
fn a_thread_read_in_trash_is_not_searched_for_elsewhere() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    show_until(&mut t, "trash", " Trash ", "Binned reply");
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| !s.contains(" Trash ") && s.contains("From    Eve"))
        .unwrap();
    thread::sleep(Duration::from_millis(500));
    let screen = t.screen();
    quit(t);
    assert!(screen.row_text(0).contains(" 1/1 "), "{screen}");
    assert!(!searched_thread(&server), "{:#?}", server.commands());
}

// Elsewhere each Message is a Thread of its own: there is nothing to look for.
#[test]
fn a_server_without_gmail_is_not_searched_for_the_thread() {
    let server = gmail();
    server.without_gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Enter).unwrap();
    t.wait_until(reading).unwrap();
    // Asked after Reading opened: the IDLE after its store follows any search.
    t.send(Key::Char('U')).unwrap();
    wait_for(|| {
        let commands = server.commands();
        let store = commands.iter().position(|c| c.starts_with("UID STORE"));
        store.is_some_and(|store| commands[store..].iter().any(|c| c == "IDLE"))
    });
    assert!(!searched_thread(&server), "{:#?}", server.commands());
    quit(t);
}

// A Search's match keeps the Messages its Thread has elsewhere, each
// once: the reply in Sent, a Folder no sync has read, stays in its stack.
// At a Message the Thread alone found, which has no Folder, a body the
// stack still lacks is asked of the shown Folder.
#[test]
fn at_a_message_found_with_its_thread_new_mail_comes_from_the_shown_folder() {
    let server = gmail();
    server.stall(Stall::Index);
    let home = Home::for_server(&server);
    // Tall enough for the whole stack, so no scroll moves the cursor.
    let mut t = home
        .terminal()
        .size(100, 80)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Count me in")).unwrap();
    wait_for(|| idles(&server) > 0);
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.row_text(0).contains(" 2/2 ")).unwrap();
    t.send(Key::Char('p')).unwrap();
    t.send(Key::Char(' ')).unwrap();
    t.wait_until(|s| s.row_text(0).contains(" 1/2 ") && s.contains("The coast?"))
        .unwrap();

    server.deliver(
        message(
            "Cid",
            ("Re: Trip plans", "Cid joins"),
            "2024-03-04T09:00:00Z",
        )
        .in_thread(0)
        .unread(),
    );
    t.wait_until(|s| s.row_text(0).contains(" 1/3 ") && s.contains("Cid joins"))
        .unwrap();
    quit(t);
}

#[test]
fn a_search_match_reads_the_messages_of_its_thread_elsewhere() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.row_text(0).contains(" 2/2 ")).unwrap();
    t.send(Key::Char('q')).unwrap();
    t.wait_until(|s| s.contains("Bob (2)")).unwrap();

    t.send(Key::Char('/')).unwrap();
    t.send_str("trip").unwrap();
    t.wait_until(|s| !s.contains("Newsletter") && s.contains("Bob (2)"))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.row_text(0).contains(" 2/2 ")).unwrap();
    t.send(Key::Char('g')).unwrap();
    t.wait_until(|s| s.contains("The coast?")).unwrap();
    quit(t);
}

/// Reading Bob's Thread, on the Account's Message, which the Thread alone
/// finds; `$EDITOR` leaves a Draft as it opened.
fn on_the_sent_message(server: &FakeImap, home: &Home) -> Terminal {
    let mut t = home
        .terminal()
        .size(100, 20)
        .env("EDITOR", "true")
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Count me in")).unwrap();
    wait_for(|| idles(server) > 0 && home.cached_bodies() > 0);
    // Holds the background passes: each refills the Thread from the Cache.
    server.stall(Stall::Examined);
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.row_text(0).contains(" 2/2 ")).unwrap();
    // The resync after the Thread's fetch refills it too.
    wait_for(|| idles_after_the_thread(server));
    t.send(Key::Char('p')).unwrap();
    t.wait_until(|s| s.contains("▎me  Trip plans") || s.contains("▎me  The coast?"))
        .unwrap();
    t
}

fn drafts(home: &Home) -> usize {
    std::fs::read_dir(home.drafts_dir()).map_or(0, |entries| {
        entries
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .path()
                    .extension()
                    .is_some_and(|x| x == "eml")
            })
            .count()
    })
}

// A Message the Thread alone finds has no Folder to fetch from: it is
// forwarded from the Cache, unless it attaches files the Cache lacks.
#[test]
fn a_message_found_with_its_thread_forwards_from_the_cache() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = on_the_sent_message(&server, &home);
    t.send(Key::Char('F')).unwrap();
    t.wait_until(|s| s.contains("Saved to Drafts")).unwrap();
    quit(t);
    assert_eq!(drafts(&home), 1);
}

#[test]
fn a_message_found_with_its_thread_that_attaches_files_forwards_from_its_folder() {
    let body = FakeBody::multipart(
        "mixed",
        vec![
            FakeBody::plain("The coast?"),
            FakeBody::file("application", "pdf").disposition_param("filename", "map.pdf"),
        ],
    );
    let server = gmail_sending(body);
    let home = Home::for_server(&server);
    let mut t = on_the_sent_message(&server, &home);
    t.send(Key::Char('F')).unwrap();
    t.wait_until(|s| s.contains("open the Message from its Folder"))
        .unwrap();
    quit(t);
    assert_eq!(drafts(&home), 0);
}

// Its body gone from the Cache, such a Message is not downloaded, and no
// wait for a body no Folder can bring starts.
#[test]
fn a_reply_to_a_message_found_with_its_thread_and_not_downloaded_says_so() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = on_the_sent_message(&server, &home);
    let bob = server.msgid(FIRST_UID + 1).cast_signed();
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    cache
        .execute("DELETE FROM body WHERE key != ?1", [bob])
        .unwrap();
    drop(cache);

    t.send(Key::Char('r')).unwrap();
    // Back on Bob, the screen has taken the key after `r`.
    t.send(Key::Char('n')).unwrap();
    let screen = t.snapshot_after(|s| s.contains("▎From    Bob")).unwrap();
    assert!(!screen.contains("fetching"), "{screen}");
    quit(t);
    assert_eq!(drafts(&home), 0);
}
