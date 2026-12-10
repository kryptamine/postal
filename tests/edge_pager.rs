use crate::support;

use support::{
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage, Outage, Stall},
    home::Home,
    picker::{picked, picker},
    quit, wait_for,
};
use termlens::{Key, Terminal};

const ITEMS: &str = "(UID FLAGS INTERNALDATE ENVELOPE X-GM-MSGID X-GM-THRID BODYSTRUCTURE BODY.PEEK[HEADER.FIELDS (FROM)])";

fn postal(home: &Home) -> Terminal {
    home.terminal()
        .size(120, 30)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

/// Message 1 is the oldest, by sequence number and by date alike.
fn messages(count: i64) -> Vec<FakeMessage> {
    (1..=count)
        .map(|n| {
            let date = chrono::DateTime::UNIX_EPOCH + chrono::Duration::hours(n);
            let body = FakeBody::plain(&format!("Body of message {n}"));
            FakeMessage::new("Sender", &format!("Message {n}"), &date.to_rfc3339()).body(body)
        })
        .collect()
}

fn idles(server: &FakeImap) -> usize {
    server.commands().iter().filter(|c| *c == "IDLE").count()
}

/// Whether a connection idled once `command` was sent.
fn idles_after(server: &FakeImap, command: &str) -> bool {
    let commands = server.commands();
    let sent = commands.iter().position(|c| c == command);
    sent.is_some_and(|at| commands[at..].iter().any(|c| c == "IDLE"))
}

fn sent(server: &FakeImap, command: &str) -> bool {
    server.commands().iter().any(|c| c == command)
}

fn cached(home: &Home, folder: &str, sql: &str) -> i64 {
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    let sql = format!("SELECT {sql} FROM message WHERE mailbox = ?1");
    cache.query_row(&sql, [folder], |row| row.get(0)).unwrap()
}

/// The UIDs missing between the oldest and the newest cached row.
fn gap(home: &Home, folder: &str) -> i64 {
    cached(
        home,
        folder,
        "coalesce(max(uid) - min(uid) + 1 - count(*), 0)",
    )
}

fn logged(home: &Home, text: &str) -> bool {
    std::fs::read_to_string(home.log_path()).is_ok_and(|log| log.contains(text))
}

/// The Preview's title: the selection's place in the Message List.
fn place(t: &mut Terminal, place: &str) {
    t.wait_until(|s| s.row_text(0).contains(&format!(" {place} ")))
        .unwrap();
}

/// Opens the picker, types `query` and shows the best match.
fn show(t: &mut Terminal, query: &str) {
    t.send(Key::Char('f')).unwrap();
    t.wait_until(|s| !picker(s).is_empty()).unwrap();
    t.send_str(query).unwrap();
    // Settled, since mid-frame the old rows can still stand under the new query.
    t.snapshot_after(|s| {
        picker(s).first().is_some_and(|q| q.ends_with(query)) && !picked(s).is_empty()
    })
    .unwrap();
    t.send(Key::Enter).unwrap();
}

// The Folder pass's first page replaced the rows while the sync
// connection's first fetch had its last page in flight; that page landed
// below rows it did not meet, a gap IDLE's numbering cannot hold.
#[test]
fn a_page_in_flight_writes_nothing_below_rows_replaced_meanwhile() {
    let server = FakeImap::start(messages(3));
    server.add_folder("Archive", &[], messages(200));
    let home = Home::for_server(&server);
    server.stall(Stall::Examined);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Message 3")).unwrap();
    // The Folder pass's own first fetch of Archive, held.
    wait_for(|| sent(&server, &format!("FETCH 101:* {ITEMS}")));
    wait_for(|| idles(&server) > 0);

    server.also_stall(Stall::Oldest);
    show(&mut t, "archive");
    wait_for(|| sent(&server, &format!("FETCH 1:50 {ITEMS}")));
    wait_for(|| cached(&home, "Archive", "count(*)") == 150);

    server.stall(Stall::Oldest);
    wait_for(|| cached(&home, "Archive", "count(*)") == 100);
    server.release();
    wait_for(|| idles_after(&server, &format!("FETCH 1:50 {ITEMS}")));
    quit(t);
    assert_eq!(gap(&home, "Archive"), 0);
}

// A page fetched under the old UIDVALIDITY names other Messages than the
// rows the sync connection refetched meanwhile: written, it would add
// Messages the Folder does not hold.
#[test]
fn a_page_fetched_under_an_old_uidvalidity_writes_nothing() {
    let server = FakeImap::start(Vec::new());
    server.add_folder("Archive", &[], messages(200));
    let home = Home::for_server(&server);
    server.stall(Stall::Examined);
    let mut t = postal(&home);
    // The Folder pass's newest page of Archive, then its older page, held.
    wait_for(|| sent(&server, &format!("FETCH 101:* {ITEMS}")));
    server.stall(Stall::Oldest);
    wait_for(|| sent(&server, &format!("FETCH 1:100 {ITEMS}")));
    server.stall(Stall::Examined);
    assert_eq!(cached(&home, "Archive", "count(*)"), 100);

    // The newest 500 keep the oldest cached UID, 201: UIDVALIDITY alone moved.
    server.renumber_folder("Archive", messages(700));
    show(&mut t, "archive");
    wait_for(|| idles_after(&server, &format!("FETCH 201:250 {ITEMS}")));
    assert_eq!(cached(&home, "Archive", "min(uid)"), 201);

    server.release();
    wait_for(|| logged(&home, "the rows of Archive moved under a page"));
    quit(t);
    assert_eq!(cached(&home, "Archive", "count(*)"), 500);
    assert_eq!(cached(&home, "Archive", "min(uid)"), 201);
}

// A Folder gone from the server has no page to give: the Cache keeps its
// rows, and the Message List asks for no other page.
#[test]
fn a_folder_gone_before_its_page_keeps_its_rows() {
    let server = FakeImap::start(messages(3));
    server.add_folder("Archive", &[], messages(600));
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    wait_for(|| idles(&server) > 0);
    show(&mut t, "archive");
    t.wait_until(|s| s.contains("Message 600")).unwrap();
    wait_for(|| idles_after(&server, &format!("FETCH 101:150 {ITEMS}")));

    server.remove_folder("Archive");
    server.clear_commands();
    t.send(Key::Char('G')).unwrap();
    wait_for(|| sent(&server, "EXAMINE \"Archive\""));
    std::thread::sleep(std::time::Duration::from_millis(300));
    quit(t);
    assert!(
        server.sequence_fetches().is_empty(),
        "{:#?}",
        server.commands()
    );
    let examined = server.commands();
    let examined = examined
        .iter()
        .filter(|c| c.starts_with("EXAMINE \"Archive\""));
    assert_eq!(examined.count(), 1, "{:#?}", server.commands());
    assert_eq!(cached(&home, "Archive", "count(*)"), 500);
}

// The page that reaches the first Message says nothing is below it, so
// the end of the Message List asks the server for no other page.
#[test]
fn the_last_page_says_nothing_is_below() {
    let server = FakeImap::start(messages(700));
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    place(&mut t, "1/500");
    wait_for(|| idles(&server) > 0);

    t.send(Key::Char('G')).unwrap();
    place(&mut t, "500/700");
    t.send(Key::Char('G')).unwrap();
    place(&mut t, "700/700");
    std::thread::sleep(std::time::Duration::from_millis(300));
    quit(t);
    let lookup = format!("UID FETCH {FIRST_UID} UID");
    assert!(
        !server.commands().contains(&lookup),
        "{:#?}",
        server.commands()
    );
}

// A page of older mail is asked for once the selection nears the end of
// the Message List, not while it is still far from it.
#[test]
fn an_older_page_waits_until_the_selection_nears_the_end() {
    let server = FakeImap::start(messages(700));
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    place(&mut t, "1/500");
    wait_for(|| idles(&server) > 0);
    let lookup = format!("UID FETCH {} UID", FIRST_UID + 200);
    for _ in 0..10 {
        t.send(Key::Char('j')).unwrap();
    }

    place(&mut t, "11/500");
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(!sent(&server, &lookup), "{:#?}", server.commands());

    t.send(Key::Char('G')).unwrap();
    place(&mut t, "500/700");
    wait_for(|| sent(&server, &lookup));
    quit(t);
}

// The end reached says nothing of the same Folder made anew under another
// UIDVALIDITY: its newest rows stop short of the end, and the end pages again.
#[test]
fn a_folder_made_anew_after_its_end_was_reached_pages_again() {
    let server = FakeImap::start(messages(700));
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    place(&mut t, "1/500");
    wait_for(|| idles(&server) > 0);
    t.send(Key::Char('G')).unwrap();
    place(&mut t, "500/700");
    t.send(Key::Char('G')).unwrap();
    place(&mut t, "700/700");

    server.fail(Outage::Offline);
    server.renumber(messages(700));
    server.clear_commands();
    server.recover();
    wait_for(|| cached(&home, "INBOX", "min(uid)") == 201);
    t.send(Key::Char('G')).unwrap();
    wait_for(|| sent(&server, &format!("FETCH 1:200 {ITEMS}")));
    wait_for(|| cached(&home, "INBOX", "count(*)") == 700);
    quit(t);
}

// The count goes on from the pages already written, so it does not fall
// back to zero while the next page is on its way.
#[test]
fn a_first_fetch_counts_the_pages_written() {
    let server = FakeImap::start(messages(150));
    let home = Home::for_server(&server);
    server.stall(Stall::Oldest);
    let mut t = postal(&home);
    let status = |s: &termlens::Screen| s.row_text(s.rows() - 1);
    t.wait_until(|s| status(s).contains("syncing 100/150"))
        .unwrap();
    server.release();
    t.wait_until(|s| !status(s).contains("syncing")).unwrap();
    quit(t);
}

// A first fetch brings the rows below itself: the end of its Message List
// asks no other connection for an older page meanwhile.
#[test]
fn a_folder_in_its_first_fetch_asks_for_no_older_page() {
    let server = FakeImap::start(messages(700));
    let home = Home::for_server(&server);
    server.stall(Stall::Older);
    let mut t = postal(&home);
    wait_for(|| sent(&server, &format!("FETCH 601:650 {ITEMS}")));
    place(&mut t, "1/50");

    t.send(Key::Char('G')).unwrap();
    place(&mut t, "50/50");
    std::thread::sleep(std::time::Duration::from_millis(300));
    let lookup = format!("UID FETCH {} UID", FIRST_UID + 650);
    let asked = sent(&server, &lookup);
    server.release();
    quit(t);
    assert!(!asked, "{:#?}", server.commands());
}
