use crate::support;

use std::time::Duration;

use support::{
    card::selected_subject,
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage, Stall},
    home::Home,
    log_says,
    picker::{show, show_until, wait_picked},
    postal, quit,
    screen::hint_line,
    wait_for,
};
use termlens::{Key, Screen, Terminal};

const ITEMS: &str = "(UID FLAGS INTERNALDATE ENVELOPE X-GM-MSGID X-GM-THRID X-GM-LABELS BODYSTRUCTURE BODY.PEEK[HEADER.FIELDS (FROM)])";

fn idles(server: &FakeImap) -> usize {
    server.commands().iter().filter(|c| *c == "IDLE").count()
}

/// Starts Postal and waits until the sync is done and idling.
fn idling(server: &FakeImap, home: &Home) -> Terminal {
    let t = postal(home);
    wait_for(|| idles(server) > 0);
    t
}

/// Whether the card naming `sender` shows the Unread marker; `None` when
/// no card on screen names it.
fn card(screen: &Screen, sender: &str) -> Option<bool> {
    let row = support::card::row_of(screen, sender)?;
    Some(support::card::unread(screen, row))
}

fn message(sender: &'static str, subject: &str, date: &str) -> FakeMessage {
    FakeMessage::new(sender, subject, date).body(FakeBody::plain(&format!("Body of {subject}")))
}

/// UIDs 101 to 104, newest first Carol, Alice, Dave, Bob; Carol Unread.
fn four_messages() -> Vec<FakeMessage> {
    vec![
        message("Alice", "Second newest", "2024-03-02T09:00:00Z"),
        message("Bob", "Oldest", "2023-12-31T23:59:00Z"),
        message("Carol", "Newest", "2024-05-10T08:30:00Z").unread(),
        message("Dave", "Third", "2024-01-15T12:00:00Z"),
    ]
}

/// A Message a day from 2024-01-01, UIDs from `FIRST_UID` on.
fn daily(subjects: &[&str]) -> Vec<FakeMessage> {
    subjects
        .iter()
        .zip(1..)
        .map(|(subject, day)| {
            FakeMessage::new("Sender", subject, &format!("2024-01-{day:02}T10:00:00Z"))
        })
        .collect()
}

#[test]
fn new_mail_appears_above_and_the_selection_stays_on_its_message() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| {
        selected_subject(s).as_deref() == Some("Second newest")
            && s.contains("Body of Second newest")
    })
    .unwrap();

    let uid = server.deliver(message("Erin", "Brand new", "2024-06-01T00:00:00Z").unread());
    let screen = t
        .snapshot_after(|s| s.contains("Body of Brand new"))
        .unwrap();
    wait_picked(&mut t, "Inbox 2 / 5");
    quit(t);

    assert_eq!(card(&screen, "Erin"), Some(true), "{screen}");
    assert_eq!(
        selected_subject(&screen).as_deref(),
        Some("Second newest"),
        "{screen}"
    );
    let commands = server.commands();
    let fetch = format!("UID FETCH {uid}:* {ITEMS}");
    let after_done = commands.iter().skip_while(|c| *c != "DONE");
    assert!(after_done.clone().any(|c| *c == fetch), "{commands:#?}");
    // Phase 2 cuts the new row's Snippet, then the connection idles again.
    let snippet = after_done.clone().position(|c| c.contains("BODY.PEEK[1]<"));
    let idle = after_done.clone().position(|c| c == "IDLE");
    assert!(snippet.is_some() && snippet < idle, "{commands:#?}");
}

// A new row shows once, Snippet and all, never as a sender over a blank
// line while its Snippet is fetched.
#[test]
fn new_mail_shows_with_its_snippet_at_once() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();
    // The last of the background passes, each of which shows the Inbox anew.
    wait_for(|| log_says(&home, "read every envelope of INBOX"));

    server.stall(Stall::Part);
    server.deliver(message("Erin", "Brand new", "2024-06-01T00:00:00Z").unread());
    wait_for(|| {
        let commands = server.commands();
        let after_done = commands.iter().skip_while(|c| *c != "DONE");
        after_done.clone().any(|c| c.contains("BODY.PEEK[1]<"))
    });
    std::thread::sleep(Duration::from_millis(300));
    let screen = t.screen();
    assert!(!screen.contains("Erin"), "{screen}");

    server.release();
    let screen = t.snapshot_after(|s| s.contains("Erin")).unwrap();
    assert!(screen.contains("Body of Brand new"), "{screen}");
    quit(t);
}

#[test]
fn an_expunged_selection_moves_to_the_next_older_row_and_the_preview_follows() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| s.contains("Body of Second newest"))
        .unwrap();

    server.expunge(FIRST_UID);
    let screen = t
        .snapshot_after(|s| !s.contains("Alice") && s.contains("Body of Third"))
        .unwrap();
    quit(t);
    assert_eq!(
        selected_subject(&screen).as_deref(),
        Some("Third"),
        "{screen}"
    );
}

// Each EXPUNGE renumbers the Messages after it: read against the old
// numbers, the second one would take out Bob instead of Carol.
#[test]
fn expunges_in_one_burst_each_renumber_the_rest() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();

    server.expunge(FIRST_UID);
    server.expunge(FIRST_UID + 2);
    let screen = t
        .snapshot_after(|s| !s.contains("Alice") && !s.contains("Carol"))
        .unwrap();
    wait_picked(&mut t, "Inbox 2");
    quit(t);
    for kept in ["Bob", "Dave"] {
        assert!(screen.contains(kept), "{kept}: {screen}");
    }

    assert_eq!(
        selected_subject(&screen).as_deref(),
        Some("Third"),
        "{screen}"
    );
}

#[test]
fn a_flag_change_updates_unread_and_the_count() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);

    server.set_seen(FIRST_UID + 2, true);
    server.set_seen(FIRST_UID + 1, false);
    let screen = t
        .snapshot_after(|s| card(s, "Carol") == Some(false) && card(s, "Bob") == Some(true))
        .unwrap();
    wait_picked(&mut t, "Inbox 1 / 4");
    quit(t);
    assert_eq!(card(&screen, "Alice"), Some(false), "{screen}");
}

// Flags announced with new mail are taken in for the rows held before it:
// the fetch of the new rows reads only theirs.
#[test]
fn a_flag_change_announced_with_new_mail_is_taken_in() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);
    t.wait_until(|s| card(s, "Bob") == Some(false)).unwrap();

    server.clear_commands();
    let new = message("Erin", "Brand new", "2024-06-01T00:00:00Z");
    server.set_seen_and_deliver(FIRST_UID + 1, false, new);
    let screen = t
        .snapshot_after(|s| s.contains("Brand new") && card(s, "Bob") == Some(true))
        .unwrap();
    wait_for(|| idles(&server) > 0);
    quit(t);
    assert_eq!(card(&screen, "Erin"), Some(false), "{screen}");
    // Taken in from the announcement, with no resync to find it.
    let commands = server.commands();
    assert!(
        !commands.iter().any(|c| c.starts_with("SELECT")),
        "{commands:#?}"
    );
}

// A Message expunged in the burst that announced it was never cached:
// its number is one past the rows held, and there is nothing to take out.
#[test]
fn a_message_gone_before_it_was_fetched_changes_nothing() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();

    server.deliver_fleeting();
    wait_for(|| idles(&server) > 1);
    server.deliver(message("Erin", "Brand new", "2024-06-01T00:00:00Z"));
    let screen = t.snapshot_after(|s| s.contains("Brand new")).unwrap();
    quit(t);
    for kept in ["Alice", "Bob", "Carol", "Dave"] {
        assert!(screen.contains(kept), "{kept}: {screen}");
    }

    let log = std::fs::read_to_string(home.log_path()).unwrap();
    assert!(!log.contains("retrying in"), "{log}");
}

// A cached row expunged while older Messages lie past the Cache is found
// past them: counted from the first cached row, another would go.
#[test]
fn an_expunge_past_older_messages_takes_out_its_own_row() {
    let messages = (0..503)
        .map(|i| {
            let date = chrono::DateTime::UNIX_EPOCH + chrono::Duration::hours(i);
            FakeMessage::new("Sender", &format!("Message {}", i + 1), &date.to_rfc3339())
        })
        .collect();
    let server = FakeImap::start_left_alone(messages);
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);
    t.wait_until(|s| s.contains("Message 503 ")).unwrap();

    server.clear_commands();
    server.expunge(FIRST_UID + 501);
    let screen = t
        .snapshot_after(|s| !s.contains("Message 502 ") && s.contains("Message 503 "))
        .unwrap();
    wait_for(|| idles(&server) > 0);
    quit(t);
    assert!(screen.contains("Message 501 "), "{screen}");
    // Neither a resync nor, on the `EXISTS` after it, a fetch of new rows.
    let commands = server.commands();
    assert!(
        !commands
            .iter()
            .any(|c| c.starts_with("SELECT") || c.contains(":* (UID FLAGS")),
        "{commands:#?}"
    );
}

// Gmail only predicts `UIDNEXT`: a Message an open counts at or past it
// is numbered with the rest, or an expunge after it would take a neighbour.
#[test]
fn an_expunge_after_mail_at_a_late_uidnext_takes_out_its_own_row() {
    let server = FakeImap::start(daily(&["One", "Two", "Three", "Four"]));
    let home = Home::for_server(&server);
    quit(idling(&server, &home));
    server.forget_last_run();
    server.deliver_ahead_of_uid_next(FakeMessage::new(
        "Sender",
        "Just in",
        "2024-06-01T10:00:00Z",
    ));

    let mut t = idling(&server, &home);
    t.wait_until(|s| s.contains("Just in")).unwrap();
    server.expunge(FIRST_UID + 2);
    let screen = t.snapshot_after(|s| !s.contains("Three")).unwrap();
    quit(t);
    assert!(
        screen.contains("Two") && screen.contains("Four"),
        "{screen}"
    );
}

// Both at once: the oldest cached Message gone while Postal was closed, and
// a Message past a late `UIDNEXT`. A miscount of either takes out a neighbour.
#[test]
fn an_expunge_after_the_oldest_went_and_mail_at_a_late_uidnext_takes_out_its_own_row() {
    let server = FakeImap::start(daily(&["One", "Two", "Three", "Four", "Five"]));
    let home = Home::for_server(&server);
    quit(idling(&server, &home));
    server.forget_last_run();
    server.expunge(FIRST_UID);
    server.deliver_ahead_of_uid_next(FakeMessage::new(
        "Sender",
        "Just in",
        "2024-06-01T10:00:00Z",
    ));

    let mut t = idling(&server, &home);
    t.wait_until(|s| s.contains("Just in") && !s.contains("One"))
        .unwrap();
    server.expunge(FIRST_UID + 2);
    let screen = t.snapshot_after(|s| !s.contains("Three")).unwrap();
    quit(t);
    for kept in ["Two", "Four", "Five", "Just in"] {
        assert!(screen.contains(kept), "{kept}: {screen}");
    }
}

// With the oldest cached Message gone the rest are numbered back from the
// newest, past those older than the Cache.
#[test]
fn an_expunge_after_the_oldest_cached_message_went_takes_out_its_own_row() {
    let hourly = |i: i64| {
        let date = chrono::DateTime::UNIX_EPOCH + chrono::Duration::hours(i);
        FakeMessage::new("Sender", &format!("Message {i}"), &date.to_rfc3339())
    };
    let server = FakeImap::start_left_alone((1..=503).map(hourly).collect());
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);
    t.wait_until(|s| s.contains("Message 503 ")).unwrap();
    quit(t);

    // UID 104 is the oldest of the Cache's 104 to 603.
    server.expunge(FIRST_UID + 3);
    server.deliver(hourly(504));
    server.forget_last_run();
    let mut t = idling(&server, &home);
    t.wait_until(|s| s.contains("Message 504 ")).unwrap();

    server.expunge(FIRST_UID + 501);
    let screen = t.snapshot_after(|s| !s.contains("Message 502 ")).unwrap();
    quit(t);
    for kept in [501, 503, 504] {
        assert!(screen.contains(&format!("Message {kept} ")), "{screen}");
    }
}

// Messages older than the Cache still count in the sequence numbers: an
// expunge among them shifts every cached row's number down by one.
#[test]
fn an_expunge_older_than_the_cache_renumbers_the_cached_rows() {
    let messages = (0..503)
        .map(|i| {
            let date = chrono::DateTime::UNIX_EPOCH + chrono::Duration::hours(i);
            FakeMessage::new("Sender", &format!("Message {}", i + 1), &date.to_rfc3339())
        })
        .collect();
    let server = FakeImap::start_left_alone(messages);
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);

    // UID 101 is older than the Cache's 104 to 603.
    server.expunge(FIRST_UID);
    wait_for(|| idles(&server) > 1);
    server.set_seen(FIRST_UID + 502, false);
    wait_picked(&mut t, "Inbox 1 / 502");
    let screen = t.snapshot_after(|s| s.contains("Message 503")).unwrap();
    quit(t);

    let marked = |subject: &str| {
        let row = (1..screen.rows()).find(|&row| support::card::subject(&screen, row) == subject);
        row.map(|row| support::card::unread(&screen, row - 1))
    };

    assert_eq!(marked("Message 503"), Some(true), "{screen}");
    assert_eq!(marked("Message 502"), Some(false), "{screen}");
}

// The IMAP library keeps at most 100 announcements and drops the rest
// unseen: a bulk delete past that must still remove exactly its rows.
#[test]
fn a_burst_past_what_the_library_keeps_still_removes_every_row() {
    let messages = (0..300)
        .map(|i| {
            let date = chrono::DateTime::UNIX_EPOCH + chrono::Duration::hours(i);
            FakeMessage::new("Sender", &format!("Message {}", i + 1), &date.to_rfc3339())
        })
        .collect();
    let server = FakeImap::start(messages);
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);
    t.wait_until(|s| s.contains("Message 300 ")).unwrap();

    // Messages 151 to 300, the newest half.
    server.expunge_range(FIRST_UID + 150..=FIRST_UID + 299);
    let screen = t
        .snapshot_after(|s| s.contains("Message 150 ") && !s.contains("Message 300 "))
        .unwrap();
    quit(t);
    assert!(!screen.contains("Message 151 "), "{screen}");
}

// Online, ^r resyncs the shown Folder instead of waiting for IDLE to
// announce a change.
#[test]
fn ctrl_r_resyncs_the_shown_folder() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();
    server.clear_commands();

    t.send(Key::Ctrl('r')).unwrap();
    wait_for(|| idles(&server) > 0);
    quit(t);
    let commands = server.commands();
    let select = commands.iter().position(|c| c == "SELECT \"INBOX\"");
    let idle = commands.iter().position(|c| c == "IDLE");
    assert!(select.is_some() && select < idle, "{commands:#?}");
}

// Fresh mail is news for a moment only: the slot falls silent again.
#[test]
fn updated_just_now_goes_after_a_while() {
    // All read: no Dwell redraws the screen when the text should go.
    let read = vec![message("Alice", "Newest", "2024-05-10T08:30:00Z")];
    let server = FakeImap::start(read);
    let home = Home::for_server(&server);
    let mut t = home
        .terminal()
        .size(140, 30)
        // Past the first sync's background work, so only the fade redraws.
        .env("POSTAL_FRESH", "6")
        .timeout(Duration::from_secs(15))
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| hint_line(s).contains("updated just now"))
        .unwrap();
    t.wait_until(|s| s.contains("Body of Newest") && !hint_line(s).contains("updated"))
        .unwrap();
    quit(t);
}

// ^r answers at once in the hint line, though a resync with nothing new
// changes nothing on screen.
#[test]
fn ctrl_r_says_updating_until_the_resync_ends() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();

    server.stall(Stall::Fetch);
    t.send(Key::Ctrl('r')).unwrap();
    t.wait_until(|s| hint_line(s).contains("updating…"))
        .unwrap();
    server.release();
    t.wait_until(|s| !hint_line(s).contains("updating…"))
        .unwrap();
    quit(t);
}

fn cached_plans(home: &Home, sql: &str) -> i64 {
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    let sql = format!("SELECT {sql} FROM message WHERE mailbox = 'Projects'");
    cache.query_row(&sql, [], |row| row.get(0)).unwrap()
}

/// Projects shown and watched by IDLE, renumbered to hold Strangers 1 to 300
/// and cached anew by the fetch connection, which IDLE does not know of.
fn refetched_under_idle(server: &FakeImap, home: &Home) -> Terminal {
    // The Folder pass walks it alone, so Projects keeps its newest page only.
    server.add_folder("[Gmail]/All Mail", &["\\All"], Vec::new());
    let plans = message("Bob", "Plans", "2024-02-01T09:00:00Z");
    server.add_folder("Projects", &[], vec![plans]);
    let mut t = idling(server, home);
    show_until(&mut t, "projects", "Projects", "Body of Plans");
    // Renumbered amid its resync, the sync connection would find it out itself.
    wait_for(|| {
        let commands = server.commands();
        let shown = commands.iter().rposition(|c| c == "SELECT \"Projects\"");
        shown.is_some_and(|at| commands[at..].iter().any(|c| c == "IDLE"))
    });

    let strangers = (1..=300).map(|n| {
        let date = chrono::DateTime::UNIX_EPOCH + chrono::Duration::hours(n);
        message("Yan", &format!("Stranger {n}"), &date.to_rfc3339())
    });
    server.renumber_folder("Projects", strangers.collect());
    // The UID of a Message newer than the fetch connection's open opens the
    // Folder anew, which finds it renumbered.
    wait_for(|| {
        std::fs::read_to_string(home.log_path())
            .unwrap()
            .contains("UIDVALIDITY of Projects changed")
    });
    wait_for(|| cached_plans(home, "min(uid)") == 201);
    t
}

// What this connection hears belongs to the old numbering, whose UIDs would
// be written among the new ones: it selects the Folder again instead.
#[test]
fn a_shown_folder_refetched_under_idle_is_selected_again() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    let t = refetched_under_idle(&server, &home);

    server.clear_commands();
    server.deliver_to(
        "Projects",
        message("Yan", "One more", "2024-06-01T09:00:00Z"),
    );
    wait_for(|| cached_plans(&home, "max(uid)") == 301);
    quit(t);
    let commands = server.commands();
    let at = |sent: &str| commands.iter().position(|c| c.starts_with(sent));
    assert!(
        at("SELECT \"Projects\"").is_some_and(|select| Some(select) < at("UID FETCH 301:*")),
        "{commands:#?}"
    );
}

// A delete names the new UIDs, which the Folder still open under IDLE does
// not have: it is selected again, or the delete would be dropped as stale.
#[test]
fn a_delete_reaches_a_folder_refetched_under_idle() {
    let server = FakeImap::start(four_messages());
    server.add_folder("[Gmail]/Trash", &["\\Trash"], Vec::new());
    let home = Home::for_server(&server);
    let mut t = refetched_under_idle(&server, &home);
    // The Preview's: the list has it before the rows of the old UIDs go.
    t.wait_until(|s| s.contains("Subject Stranger 300"))
        .unwrap();
    t.send(Key::Backspace).unwrap();
    wait_for(|| server.subjects("[Gmail]/Trash") == ["Stranger 300"]);
    quit(t);
}

// The same, while new mail is on the wire: written by the old UIDs, it would
// mix with the rows just cached.
#[test]
fn new_mail_fetched_before_a_refetch_is_not_written_after_it() {
    let server = FakeImap::start(four_messages());
    server.without_gmail();
    server.stall(Stall::Index);
    server.also_stall(Stall::Since);
    let plans = message("Bob", "Plans", "2024-02-01T09:00:00Z");
    server.add_folder("Projects", &[], vec![plans]);
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);
    wait_for(|| server.commands().iter().any(|c| c.contains("<0.32768>")));
    show(&mut t, "projects");
    // The IDLE on Projects itself: the Inbox's may start again before it.
    wait_for(|| {
        let commands = server.commands();
        let selected = commands.iter().rposition(|c| c == "SELECT \"Projects\"");
        selected.is_some_and(|at| commands[at..].iter().any(|c| c == "IDLE"))
    });

    let strangers = (1..=300).map(|n| {
        let date = chrono::DateTime::UNIX_EPOCH + chrono::Duration::hours(n);
        message("Yan", &format!("Stranger {n}"), &date.to_rfc3339())
    });
    server.renumber_folder("Projects", strangers.collect());
    wait_for(|| {
        server
            .commands()
            .iter()
            .any(|c| c.starts_with("UID FETCH 102:*"))
    });
    // Still held while the index, due in Projects next, finds it renumbered.
    server.stall(Stall::Since);
    let log = || std::fs::read_to_string(home.log_path()).unwrap();
    wait_for(|| log().contains("UIDVALIDITY of Projects changed"));
    wait_for(|| log().contains("fetched the newest 100 Messages"));
    server.clear_commands();
    server.release();
    wait_for(|| log().contains("Projects was renumbered under a fetch: none written"));
    wait_for(|| server.commands().iter().any(|c| c == "SELECT \"Projects\""));
    quit(t);
}

// As above for a resync: it starts over, as what it read belongs to the old
// numbering, and announces none of it.
#[test]
fn a_resync_overtaken_by_a_refetch_starts_over() {
    let server = FakeImap::start(four_messages());
    server.without_gmail();
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();
    quit(t);

    server.deliver(message("Eve", "While away", "2024-06-01T09:00:00Z"));
    server.forget_last_run();
    server.stall(Stall::Since);
    server.also_stall(Stall::Index);
    server.also_stall(Stall::Sequence);
    let t = postal(&home);
    wait_for(|| {
        server
            .commands()
            .iter()
            .any(|c| c.starts_with("UID FETCH 105:*"))
    });
    let strangers = (1..=300).map(|n| {
        let date = chrono::DateTime::UNIX_EPOCH + chrono::Duration::hours(n);
        message("Yan", &format!("Stranger {n}"), &date.to_rfc3339())
    });
    server.renumber_folder("INBOX", strangers.collect());
    server.stall(Stall::Since);
    let log = || std::fs::read_to_string(home.log_path()).unwrap();
    wait_for(|| log().contains("fetched the newest 100 Messages"));
    server.clear_commands();
    server.release();
    wait_for(|| log().contains("INBOX was renumbered under a fetch: none written"));
    wait_for(|| server.commands().iter().any(|c| c == "SELECT \"INBOX\""));
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    server.deliver(message("Eve", "After it", "2024-06-02T09:00:00Z"));
    wait_for(|| {
        let commands = server.commands();
        commands.iter().any(|c| c.starts_with("UID FETCH 301:*"))
    });
    quit(t);
    // The announcement finds the Folder under the numbers it was read by.
    assert!(!log().contains("the Folder was refetched under a new UIDVALIDITY"));
}
