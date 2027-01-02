//! The Labels kept current with Gmail by the sync of All Mail: changed
//! elsewhere, or on mail cached before Postal kept them. See ADR 0049.

use crate::support;

use serde_json::{Value, json};
use support::{
    card,
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage, Outage, Refusal, Stall},
    home::Home,
    log_says, quit,
    search::wait_selected,
    wait_for,
};
use termlens::{Key, Screen, Terminal};

const ALL_MAIL: &str = "[Gmail]/All Mail";

const EXAMINE: &str = "EXAMINE \"[Gmail]/All Mail\"";

const ITEMS: &str = "(UID X-GM-MSGID X-GM-LABELS)";

/// A page of Labels and 50 Messages more.
const TWO_PAGES: u32 = 250;

/// The first UID each of the two pages names; the newer is read first.
const NEWER: u32 = FIRST_UID + 50;
const OLDER: u32 = FIRST_UID;

/// Gmail with `messages` in the Inbox and the Labels `Bills` and `Trips`.
fn gmail(messages: Vec<FakeMessage>) -> FakeImap {
    let server = FakeImap::start(messages);
    server.add_folder("Bills", &[], Vec::new());
    server.add_folder("Trips", &[], Vec::new());
    server.add_all_mail(ALL_MAIL);
    server
}

fn message(sender: &'static str, subject: &str, day: u32) -> FakeMessage {
    FakeMessage::new(sender, subject, &format!("2024-03-{day:02}T09:00:00Z"))
        .body(FakeBody::plain(&format!("Body of {subject}")))
}

/// Asking for changed Labels every second.
fn postal(home: &Home) -> Terminal {
    home.terminal()
        .size(140, 30)
        .env("POSTAL_LABEL_POLL", "1")
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

/// As `postal`, asking every two minutes as it does for the user: longer
/// than a test waits, so only connecting makes it ask.
fn unpolled(home: &Home) -> Terminal {
    home.terminal()
        .size(140, 30)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

fn labelled(screen: &Screen, sender: &str, shown: &str) -> bool {
    card::row_of(screen, sender).is_some_and(|row| card::text(screen, row + 2).ends_with(shown))
}

/// `Note 0` to `Note 249`, oldest first.
fn two_pages() -> Vec<FakeMessage> {
    (0..TWO_PAGES)
        .map(|n| message("Ada", &format!("Note {n}"), 1))
        .collect()
}

fn asked(server: &FakeImap, command: &str) -> usize {
    let commands = server.commands();
    commands.iter().filter(|c| *c == command).count()
}

/// How often the page of Labels from `first` on was asked for.
fn pages(server: &FakeImap, first: u32) -> usize {
    let from = format!("UID FETCH {first},");
    let commands = server.commands();
    let asked = commands
        .iter()
        .filter(|c| c.starts_with(&from) && c.ends_with(ITEMS));
    asked.count()
}

fn page_sizes(server: &FakeImap) -> Vec<usize> {
    let commands = server.commands().into_iter();
    commands
        .filter(|c| c.starts_with("UID FETCH") && c.ends_with(ITEMS))
        .map(|c| c.split(',').count())
        .collect()
}

/// The Labels `postal message list` gives `subject`.
fn labels(home: &Home, subject: &str) -> Value {
    let output = home
        .command(env!("CARGO_BIN_EXE_postal"))
        .args(["message", "list", "--limit", "500", "--json"])
        .output()
        .unwrap();
    let rows: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap_or_default();
    rows.into_iter()
        .find(|row| row["subject"] == subject)
        .map_or(Value::Null, |mut row| row["labels"].take())
}

/// Runs Postal until every pass is done, so a later run fetches what
/// changed alone.
fn sync_whole(server: &FakeImap, home: &Home, messages: u32) {
    let t = postal(home);
    wait_for(|| log_says(home, &format!("read every envelope of {ALL_MAIL}")));
    wait_for(|| log_says(home, "read the Labels of every Message"));
    wait_for(|| {
        let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
        let count = |sql: &str| cache.query_row(sql, [], |row| row.get::<_, u32>(0));
        count("SELECT count(*) FROM message WHERE mailbox = '[Gmail]/All Mail' AND bodied")
            .is_ok_and(|indexed| indexed == messages)
            && count("SELECT count(*) FROM message WHERE NOT bodied") == Ok(0)
    });
    quit(t);
    server.forget_last_run();
}

/// Leaves the Cache as a Postal that kept no Labels did, at schema 38.
fn forget_labels(home: &Home) {
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    cache
        .execute_batch(
            "DROP TABLE label;
             DROP TABLE label_sync;
             DROP TABLE label_change;
             ALTER TABLE moved DROP COLUMN by_label;
             DROP TABLE label_hue;
             PRAGMA user_version = 38;",
        )
        .unwrap();
}

#[test]
fn a_label_changed_elsewhere_shows_while_connected() {
    let server = gmail(vec![
        message("Alice", "Rent", 1),
        message("Bob", "Lunch", 2),
    ]);
    server.label(FIRST_UID, "Bills");
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| labelled(s, "Alice", " Bills")).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));

    server.label(FIRST_UID, "Trips");
    t.wait_until(|s| labelled(s, "Alice", " Bills   Trips"))
        .unwrap();
    server.unlabel(FIRST_UID, "Bills");
    t.wait_until(|s| labelled(s, "Alice", " Trips") && !s.contains("Bills"))
        .unwrap();
    quit(t);
}

#[test]
fn a_label_changed_elsewhere_shows_on_connecting() {
    let server = gmail(vec![
        message("Alice", "Rent", 1),
        message("Bob", "Lunch", 2),
    ]);
    server.label(FIRST_UID, "Trips");
    let home = Home::for_server(&server);
    sync_whole(&server, &home, 2);

    server.label(FIRST_UID + 1, "Bills");
    server.unlabel(FIRST_UID, "Trips");
    let mut t = unpolled(&home);
    t.wait_until(|s| labelled(s, "Bob", " Bills") && labelled(s, "Alice", "Body of Rent"))
        .unwrap();

    server.fail(Outage::Offline);
    server.label(FIRST_UID, "Bills");
    server.recover();
    // The fetch connection finds itself dropped at its next command, the
    // fetch of this body.
    server.deliver(message("Carol", "Dinner", 3));
    t.wait_until(|s| labelled(s, "Alice", " Bills")).unwrap();
    quit(t);
}

#[test]
fn a_cache_from_before_gets_the_labels_of_all_its_mail_and_no_body_again() {
    let server = gmail(two_pages());
    server.label(FIRST_UID, "Bills");
    server.label(FIRST_UID + TWO_PAGES - 1, "Trips");
    let home = Home::for_server(&server);
    sync_whole(&server, &home, TWO_PAGES);
    forget_labels(&home);

    let mut t = postal(&home);
    t.wait_until(|s| labelled(s, "Ada", " Trips")).unwrap();
    wait_for(|| labels(&home, "Note 0") == json!(["Bills"]));
    quit(t);
    let commands = server.commands();
    assert!(!commands.iter().any(|c| c.contains("BODY")), "{commands:?}");
}

// The Labels of the first page change after it is read, as the rest still
// waits: the mod-sequence kept is the one from before it.
#[test]
fn a_first_read_cut_short_goes_on_and_misses_no_change() {
    let server = gmail(two_pages());
    server.label(FIRST_UID, "Bills");
    let home = Home::for_server(&server);
    sync_whole(&server, &home, TWO_PAGES);
    forget_labels(&home);

    server.stall(Stall::Listing(OLDER));
    let t = postal(&home);
    wait_for(|| pages(&server, OLDER) == 1);
    server.label(FIRST_UID + TWO_PAGES - 1, "Trips");
    server.fail(Outage::Offline);
    server.recover();
    wait_for(|| pages(&server, OLDER) == 2);
    quit(t);

    let t = postal(&home);
    wait_for(|| pages(&server, OLDER) == 3);
    server.release();
    wait_for(|| labels(&home, "Note 0") == json!(["Bills"]));
    wait_for(|| labels(&home, "Note 249") == json!(["Trips"]));
    quit(t);
    assert_eq!(pages(&server, NEWER), 1);
    // What is left starts under the last UID read, not at it.
    assert_eq!(page_sizes(&server)[..4], [200, 50, 50, 50]);
}

// Its mod-sequences start over too: asked for changes since the old one,
// the server would name none.
#[test]
fn all_mail_renumbered_is_read_anew() {
    let server = gmail(vec![
        message("Alice", "Rent", 1),
        message("Bob", "Lunch", 2),
    ]);
    let home = Home::for_server(&server);
    sync_whole(&server, &home, 2);

    server.label(FIRST_UID, "Bills");
    server.renumber_in_place(ALL_MAIL);
    let mut t = postal(&home);
    t.wait_until(|s| labelled(s, "Alice", " Bills")).unwrap();
    wait_for(|| pages(&server, 1) == 1);
    quit(t);
}

// The UIDs still to read name other Messages now, or none.
#[test]
fn all_mail_renumbered_during_a_first_read_is_read_anew() {
    let server = gmail(two_pages());
    server.label(FIRST_UID, "Bills");
    let home = Home::for_server(&server);
    sync_whole(&server, &home, TWO_PAGES);
    forget_labels(&home);

    server.stall(Stall::Listing(NEWER));
    let t = postal(&home);
    wait_for(|| pages(&server, NEWER) == 1);
    server.renumber_in_place(ALL_MAIL);
    server.release();
    wait_for(|| labels(&home, "Note 0") == json!(["Bills"]));
    wait_for(|| pages(&server, 1) == 1);
    quit(t);
}

#[test]
fn a_preview_waits_on_one_page_at_most() {
    let server = gmail(two_pages());
    let home = Home::for_server(&server);
    sync_whole(&server, &home, TWO_PAGES);
    forget_labels(&home);

    server.stall(Stall::Listing(NEWER));
    let mut t = postal(&home);
    wait_for(|| pages(&server, NEWER) == 1);
    t.send(Key::Char('/')).unwrap();
    t.send_str("\"Note 120\"").unwrap();
    wait_selected(&mut t, "Note 120");
    t.wait_until(|s| s.contains("Loading…")).unwrap();
    // The first page is answered; the second would hold the body up.
    server.stall(Stall::Listing(OLDER));
    t.wait_until(|s| !s.contains("Loading…")).unwrap();
    server.release();
    quit(t);
}

// As after a Label put on a whole search on the web.
#[test]
fn many_changes_are_read_a_page_at_a_time() {
    let server = gmail(two_pages());
    let home = Home::for_server(&server);
    sync_whole(&server, &home, TWO_PAGES);

    for uid in 0..TWO_PAGES {
        server.label(FIRST_UID + uid, "Bills");
    }

    let t = postal(&home);
    wait_for(|| labels(&home, "Note 0") == json!(["Bills"]));
    wait_for(|| labels(&home, "Note 249") == json!(["Bills"]));
    quit(t);
    assert_eq!(page_sizes(&server), [200, 50]);
}

// Gmail names no Message as changed for either.
#[test]
fn a_label_renamed_or_deleted_elsewhere_shows_on_every_message() {
    let server = gmail(two_pages());
    server.label(FIRST_UID, "Bills");
    server.label(FIRST_UID + TWO_PAGES - 1, "Bills");
    server.label(FIRST_UID, "Trips");
    let home = Home::for_server(&server);
    sync_whole(&server, &home, TWO_PAGES);
    let mut t = postal(&home);
    t.wait_until(|s| labelled(s, "Ada", " Bills")).unwrap();

    server.rename_label("Bills", Some("Invoices"), ALL_MAIL);
    t.wait_until(|s| labelled(s, "Ada", " Invoices")).unwrap();
    wait_for(|| labels(&home, "Note 0") == json!(["Invoices", "Trips"]));

    server.rename_label("Invoices", None, ALL_MAIL);
    t.wait_until(|s| !s.contains("Invoices")).unwrap();
    wait_for(|| labels(&home, "Note 0") == json!(["Trips"]));
    quit(t);
}

// Read anew, the Message has no other Labels than the Cache has by then.
#[test]
fn a_label_deleted_elsewhere_leaves_the_list_of_a_small_mailbox() {
    let server = gmail(vec![message("Ada", "Invoice 12", 1)]);
    server.label(FIRST_UID, "Bills");
    let home = Home::for_server(&server);
    sync_whole(&server, &home, 1);
    let mut t = postal(&home);
    t.wait_until(|s| labelled(s, "Ada", " Bills")).unwrap();
    // By the third poll no other pass is left to redraw the list.
    wait_for(|| asked(&server, EXAMINE) >= 3);

    server.rename_label("Bills", None, ALL_MAIL);
    t.wait_until(|s| !s.contains("Bills")).unwrap();
    quit(t);
}

// The next round is two minutes off, and only the Folder Picker lists the
// Folders meanwhile.
#[test]
fn a_label_the_folder_picker_finds_renamed_is_read_anew_at_once() {
    let server = gmail(vec![message("Ada", "Invoice 12", 1)]);
    server.label(FIRST_UID, "Bills");
    let home = Home::for_server(&server);
    sync_whole(&server, &home, 1);
    let mut t = unpolled(&home);
    wait_for(|| asked(&server, EXAMINE) >= 1);

    server.rename_label("Bills", Some("Invoices"), ALL_MAIL);
    t.send(Key::Char('f')).unwrap();
    t.wait_until(|s| s.contains("Invoices")).unwrap();
    wait_for(|| labels(&home, "Invoice 12") == json!(["Invoices"]));
    t.send(Key::Esc).unwrap();
    quit(t);
}

// As above, with the Labels changed offline being read under the old name.
#[test]
fn a_label_renamed_as_changes_are_read_is_read_anew_at_once() {
    let server = gmail(vec![
        message("Ada", "Invoice 12", 1),
        message("Bob", "Receipt 7", 2),
    ]);
    server.label(FIRST_UID, "Bills");
    let home = Home::for_server(&server);
    sync_whole(&server, &home, 2);

    server.label(FIRST_UID, "Trips");
    server.label(FIRST_UID + 1, "Trips");
    server.stall(Stall::Listing(FIRST_UID));
    let mut t = unpolled(&home);
    wait_for(|| pages(&server, FIRST_UID) == 1);
    server.rename_label("Bills", Some("Invoices"), ALL_MAIL);
    t.send(Key::Char('f')).unwrap();
    t.wait_until(|s| s.contains("Invoices")).unwrap();
    server.release();
    wait_for(|| labels(&home, "Invoice 12") == json!(["Invoices", "Trips"]));
    t.send(Key::Esc).unwrap();
    quit(t);
}

// The first page read names the old Label, as the rest still waits.
#[test]
fn a_label_renamed_during_a_first_read_is_read_anew() {
    let server = gmail(two_pages());
    server.label(FIRST_UID, "Bills");
    server.label(FIRST_UID + TWO_PAGES - 1, "Bills");
    let home = Home::for_server(&server);
    sync_whole(&server, &home, TWO_PAGES);
    forget_labels(&home);

    server.stall(Stall::Listing(OLDER));
    let mut t = postal(&home);
    wait_for(|| pages(&server, OLDER) == 1);
    server.rename_label("Bills", Some("Invoices"), ALL_MAIL);
    // Opening the Folder Picker lists the Folders.
    t.send(Key::Char('f')).unwrap();
    t.wait_until(|s| s.contains("Invoices")).unwrap();
    server.release();
    wait_for(|| labels(&home, "Note 249") == json!(["Invoices"]));
    wait_for(|| labels(&home, "Note 0") == json!(["Invoices"]));
    t.send(Key::Esc).unwrap();
    t.wait_until(|s| labelled(s, "Ada", " Invoices")).unwrap();
    quit(t);
}

// The mod-sequence moves on with the last page alone: sooner, the Labels on
// the rest would never be asked for.
#[test]
fn many_changes_cut_short_are_read_again() {
    let server = gmail(two_pages());
    let home = Home::for_server(&server);
    sync_whole(&server, &home, TWO_PAGES);
    for uid in 0..TWO_PAGES {
        server.label(FIRST_UID + uid, "Bills");
    }

    server.stall(Stall::Listing(OLDER));
    let t = postal(&home);
    wait_for(|| pages(&server, OLDER) == 1);
    server.fail(Outage::Offline);
    server.recover();
    wait_for(|| pages(&server, OLDER) == 2);
    server.release();
    wait_for(|| labels(&home, "Note 0") == json!(["Bills"]));
    quit(t);
}

#[test]
fn a_quiet_mailbox_costs_one_examine_a_round() {
    let server = gmail(vec![message("Alice", "Rent", 1)]);
    let home = Home::for_server(&server);
    sync_whole(&server, &home, 1);
    let t = postal(&home);
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    wait_for(|| asked(&server, EXAMINE) >= 4);
    server.clear_commands();
    wait_for(|| asked(&server, EXAMINE) == 2);
    let commands = server.commands();
    quit(t);
    assert_eq!(commands, [EXAMINE, EXAMINE]);
}

// The mod-sequence kept is the newest once all is read: an older one would
// have the same changes asked for every round.
#[test]
fn changes_once_read_are_not_asked_for_again() {
    let server = gmail(vec![message("Alice", "Rent", 1)]);
    let home = Home::for_server(&server);
    sync_whole(&server, &home, 1);
    server.label(FIRST_UID, "Bills");
    let mut t = postal(&home);
    t.wait_until(|s| labelled(s, "Alice", " Bills")).unwrap();
    wait_for(|| asked(&server, EXAMINE) >= 4);
    server.clear_commands();
    wait_for(|| asked(&server, EXAMINE) == 2);
    let commands = server.commands();
    quit(t);
    assert_eq!(commands, [EXAMINE, EXAMINE]);
}

// Once read to its first UID, All Mail is not listed again for the rest.
#[test]
fn a_first_read_lists_all_mail_once() {
    let server = gmail(vec![message("Alice", "Rent", 1)]);
    let home = Home::for_server(&server);
    sync_whole(&server, &home, 1);
    forget_labels(&home);
    let t = postal(&home);
    wait_for(|| asked(&server, EXAMINE) >= 4);
    quit(t);
    assert_eq!(asked(&server, "UID SEARCH UID 1:*"), 1);
}

// No Message had it, so none needs its Labels read.
#[test]
fn a_label_on_no_message_deleted_elsewhere_costs_no_read() {
    let server = gmail(vec![message("Alice", "Rent", 1)]);
    let home = Home::for_server(&server);
    sync_whole(&server, &home, 1);
    server.rename_label("Trips", None, ALL_MAIL);
    let t = postal(&home);
    wait_for(|| {
        let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
        let listed = "SELECT count(*) FROM mailbox WHERE name = 'Trips'";
        cache.query_row(listed, [], |row| row.get(0)) == Ok(0)
    });
    wait_for(|| asked(&server, EXAMINE) >= 4);
    quit(t);
    assert_eq!(asked(&server, "UID SEARCH UID 1:*"), 0);
}

// Listing the UIDs is a wait of its own: a body asked for meanwhile comes
// before the first page.
#[test]
fn a_preview_goes_before_the_first_page() {
    let server = gmail(two_pages());
    let home = Home::for_server(&server);
    sync_whole(&server, &home, TWO_PAGES);
    forget_labels(&home);

    server.stall(Stall::Search);
    let mut t = postal(&home);
    wait_for(|| asked(&server, "UID SEARCH UID 1:*") == 1);
    t.send(Key::Char('/')).unwrap();
    t.send_str("\"Note 120\"").unwrap();
    wait_selected(&mut t, "Note 120");
    t.wait_until(|s| s.contains("Loading…")).unwrap();
    server.release();
    wait_for(|| pages(&server, NEWER) == 1);
    let commands = server.commands();
    let body = commands.iter().position(|c| c.contains("BODY"));
    let page = commands.iter().position(|c| c.ends_with(ITEMS));
    assert!(body.is_some() && body < page, "{commands:?}");
    quit(t);
}

// The pages left may name the old Label, so none of them is read.
#[test]
fn a_label_renamed_between_two_pages_begins_the_read_anew() {
    let server = gmail(two_pages());
    server.label(FIRST_UID, "Bills");
    server.label(FIRST_UID + TWO_PAGES - 1, "Bills");
    let home = Home::for_server(&server);
    sync_whole(&server, &home, TWO_PAGES);
    forget_labels(&home);

    server.stall(Stall::Listing(NEWER));
    let mut t = postal(&home);
    wait_for(|| pages(&server, NEWER) == 1);
    t.send(Key::Char('/')).unwrap();
    t.send_str("\"Note 120\"").unwrap();
    wait_selected(&mut t, "Note 120");
    t.wait_until(|s| s.contains("Loading…")).unwrap();
    // The body asked for holds the connection between the two pages.
    server.stall(Stall::Body);
    wait_for(|| server.commands().iter().any(|c| c.contains("BODY")));
    server.rename_label("Bills", Some("Invoices"), ALL_MAIL);
    t.send(Key::Esc).unwrap();
    t.send(Key::Char('f')).unwrap();
    t.wait_until(|s| s.contains("Invoices")).unwrap();
    server.release();
    wait_for(|| labels(&home, "Note 0") == json!(["Invoices"]));
    t.send(Key::Esc).unwrap();
    quit(t);
    assert_eq!((pages(&server, NEWER), pages(&server, OLDER)), (2, 1));
}

#[test]
fn a_refused_read_keeps_the_connection_and_is_asked_again() {
    let server = gmail(vec![message("Alice", "Rent", 1)]);
    let home = Home::for_server(&server);
    sync_whole(&server, &home, 1);
    server.label(FIRST_UID, "Bills");
    server.refuse(Refusal::FetchIn(ALL_MAIL));
    let mut t = postal(&home);
    wait_for(|| log_says(&home, "reading Labels was refused"));
    server.accept();
    t.wait_until(|s| labelled(s, "Alice", " Bills")).unwrap();
    quit(t);
    assert!(!log_says(&home, "retrying in"));
}
