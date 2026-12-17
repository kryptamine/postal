//! Several Accounts in one run: each syncs on its own connections, the
//! Folder Picker lists a section per Account, and what is done to a
//! Message reaches the server of the Account it belongs to.

use crate::support;

use std::{fs, os::unix::fs::PermissionsExt};

use support::{
    card::selected_subject,
    editor::{saved, sending},
    fake_body::FakeBody,
    fake_imap::{APP_PASSWORD, EMAIL, FIRST_UID, FakeImap, FakeMessage, Outage, Stall},
    fake_oauth,
    fake_smtp::FakeSmtp,
    home::Home,
    picker::{picked, picker},
    quit,
    screen::hint_line,
    wait_for,
};
use tempfile::TempDir;
use termlens::{Key, Screen, Terminal};

/// The second Account, at iCloud.
const OTHER: &str = "me@icloud.example";

const WRITTEN: &str = "To: Bob Example <bob@example.com>\nSubject: Plans\n\nHi Bob\n";

/// The first Account at a Gmail-like server, the second at an iCloud-like
/// one, each sending through its own SMTP server.
struct Two {
    first: FakeImap,
    second: FakeImap,
    /// The UID of the second Account's one Message.
    bravo: u32,
    smtp: (FakeSmtp, FakeSmtp),
    home: Home,
    editor: TempDir,
}

fn two() -> Two {
    let first = vec![
        FakeMessage::new("Alice", "Alpha news", "2024-03-02T09:00:00Z")
            .body(FakeBody::plain("Body of Alpha news")),
    ];
    let second = vec![
        FakeMessage::new("Bob", "Bravo notes", "2024-03-01T09:00:00Z")
            .body(FakeBody::plain("Body of Bravo notes"))
            .unread(),
    ];
    two_with(first, second)
}

/// As `two`, with `first` and `second` in each Account's Inbox; `bravo` is
/// the UID of the second's last.
fn two_with(first: Vec<FakeMessage>, second: Vec<FakeMessage>) -> Two {
    let second = FakeImap::start(second);
    second.as_icloud();
    two_on(FakeImap::start(first), second)
}

/// As `two_with`, on servers set up as the test needs.
fn two_on(first: FakeImap, second: FakeImap) -> Two {
    let bravo = FIRST_UID + u32::try_from(second.subjects("INBOX").len()).unwrap() - 1;
    let smtp = (FakeSmtp::start(), FakeSmtp::start());
    let server = |port: u16| format!("host = \"127.0.0.1\"\nport = {port}\ntls = false\n");
    let home = Home::new(&format!(
        "email = \"{EMAIL}\"\n\n[imap]\n{}\n[smtp]\n{}\n[secrets]\nstore = \"file\"\n{}\n\
         [[account]]\nemail = \"{OTHER}\"\nprovider = \"icloud\"\n\n\
         [account.imap]\n{}\n[account.smtp]\n{}",
        server(first.port),
        server(smtp.0.port),
        fake_oauth::shared().config(),
        server(second.port),
        server(smtp.1.port),
    ));
    let secret = home.secret_path_of(OTHER);
    fs::write(&secret, format!("{APP_PASSWORD}\n")).unwrap();
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o600)).unwrap();
    let editor = tempfile::tempdir().unwrap();
    fs::write(editor.path().join("next"), WRITTEN).unwrap();
    Two {
        first,
        second,
        bravo,
        smtp,
        home,
        editor,
    }
}

fn postal(two: &Two) -> Terminal {
    spawn(two, &copying(two))
}

/// [`postal`] with an editor that ends with `:PostalSend`.
fn sending_postal(two: &Two) -> Terminal {
    spawn(two, &sending(&copying(two)))
}

fn copying(two: &Two) -> String {
    format!("cp '{}'", two.editor.path().join("next").display())
}

fn spawn(two: &Two, editor: &str) -> Terminal {
    two.home
        .terminal()
        .size(120, 30)
        .env("EDITOR", editor)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

/// The Folder Picker's rows once both Accounts have listed their Folders.
fn both_listed(screen: &Screen) -> bool {
    let rows = picked(screen);
    rows.iter().any(|r| r == OTHER) && rows.iter().any(|r| r.starts_with("Trash"))
}

/// Shows the second Account's Inbox: the Query leaves All Inboxes and
/// each Account's Inbox, the second's last.
fn second_inbox(t: &mut Terminal) {
    t.wait_until(|s| s.contains("Alpha news")).unwrap();
    t.send(Key::Char('f')).unwrap();
    t.wait_until(both_listed).unwrap();
    t.send_str("inbox").unwrap();
    t.wait_until(|s| picked(s).len() == 5).unwrap();
    t.send(Key::Down).unwrap();
    t.send(Key::Down).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| {
        picker(s).is_empty() && s.contains("Bravo notes") && !s.contains("Alpha news")
    })
    .unwrap();
}

#[test]
fn the_picker_lists_all_inboxes_first_then_a_section_per_account_and_local_drafts_last() {
    let two = two();
    two.first
        .deliver(FakeMessage::new("Carol", "Charlie plans", "2024-03-03T09:00:00Z").unread());
    let mut t = postal(&two);
    t.wait_until(|s| s.contains("Charlie plans")).unwrap();
    t.send(Key::Char('f')).unwrap();
    // Each of its counts sums the Inboxes'.
    let screen = t
        .snapshot_after(|s| both_listed(s) && picked(s).iter().any(|r| r == "All Inboxes 2 / 3"))
        .unwrap();
    let rows = picked(&screen);
    let at = |row: &str| rows.iter().position(|r| r == row).unwrap();
    assert_eq!(rows[0], "All Inboxes 2 / 3", "{rows:?}");
    assert_eq!(rows[1], EMAIL, "{rows:?}");
    assert!(rows[2].starts_with("Inbox"), "{rows:?}");
    assert!(at(OTHER) > 2, "{rows:?}");
    assert!(rows[at(OTHER) + 1].starts_with("Inbox"), "{rows:?}");
    assert_eq!(rows.last().map(String::as_str), Some("Local Drafts"));

    // Typing narrows every section, and each keeps its heading.
    t.send_str("inb").unwrap();
    let screen = t.snapshot_after(|s| picked(s).len() == 5).unwrap();
    let rows = picked(&screen);
    assert_eq!([&*rows[1], &*rows[3]], [EMAIL, OTHER], "{rows:?}");
    assert!(rows[2].starts_with("Inbox") && rows[4].starts_with("Inbox"));

    // The selection past a heading lands on the Inbox under it, not on it.
    t.send(Key::Down).unwrap();
    let screen = t.snapshot_after(|s| reversed(s, "Inbox")).unwrap();
    assert!(!reversed(&screen, EMAIL), "{screen}");
    quit(t);
}

/// Whether the first picker row starting with `text` is drawn in reverse.
fn reversed(screen: &Screen, text: &str) -> bool {
    let rows = picker(screen);
    let Some(at) = rows.iter().position(|r| r.starts_with(text)) else {
        return false;
    };
    let top = (0..screen.rows())
        .find(|&r| screen.row_text(r).contains("┌ Folders"))
        .unwrap();
    let left = screen.row_text(top).chars().position(|c| c == '┌').unwrap();
    let row = top + 1 + u16::try_from(at).unwrap();
    let col = u16::try_from(left + 2).unwrap();
    screen.cell(row, col).unwrap().style().reverse
}

#[test]
fn every_run_starts_in_all_inboxes_with_each_accounts_rows_by_arrival() {
    let two = two();
    let mut t = postal(&two);
    let screen = t
        .snapshot_after(|s| s.contains("Alpha news") && s.contains("Bravo notes"))
        .unwrap();
    assert!(screen.row_text(0).contains(" All Inboxes "), "{screen:?}");
    let row = |subject: &str| {
        (0..screen.rows())
            .find(|&r| screen.row_text(r).contains(subject))
            .unwrap()
    };
    assert!(row("Alpha news") < row("Bravo notes"), "{screen:?}");
    quit(t);
}

// In All Inboxes the bodies of the selection's neighbours are asked only
// of their own Account: another's UIDs mean other Messages there.
#[test]
fn all_inboxes_asks_each_server_for_its_own_bodies_alone() {
    let body = |text: &str| FakeBody::plain(text);
    let two = two_with(
        vec![FakeMessage::new("Alice", "Alpha news", "2024-03-03T09:00:00Z").body(body("Alpha"))],
        vec![
            FakeMessage::new("Bob", "Bravo notes", "2024-03-01T09:00:00Z").body(body("Bravo")),
            FakeMessage::new("Cid", "Charlie notes", "2024-03-02T09:00:00Z").body(body("Charlie")),
        ],
    );
    let mut t = postal(&two);
    t.wait_until(|s| s.contains("Alpha news") && s.contains("Bravo notes"))
        .unwrap();
    t.send(Key::Char('g')).unwrap();
    t.wait_until(|s| s.contains(" 1/3 ") && s.contains("│ Alpha"))
        .unwrap();
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| s.contains(" 2/3 ") && s.contains("│ Charlie"))
        .unwrap();
    quit(t);

    // Each body once, from its own server: the first holds UID 101 alone.
    let bodies = |server: &FakeImap| -> Vec<String> {
        let commands = server.commands();
        let fetches = commands.iter().filter(|c| c.contains("BODY.PEEK[HEADER]"));
        fetches
            .flat_map(|c| {
                c.split(' ')
                    .nth(2)
                    .unwrap()
                    .split(',')
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    assert_eq!(bodies(&two.first), ["101"]);
    let mut second = bodies(&two.second);
    second.sort_unstable();
    assert_eq!(second, ["101", "102"]);
}

// Picking All Inboxes while it shows changes nothing: shown anew, the list
// would lose the selection to its first row.
#[test]
fn picking_all_inboxes_again_keeps_the_selection() {
    let two = two();
    let mut t = postal(&two);
    t.wait_until(|s| s.contains("Alpha news") && s.contains("Bravo notes"))
        .unwrap();
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| selected_subject(s).as_deref() == Some("Bravo notes"))
        .unwrap();
    t.send(Key::Char('f')).unwrap();
    t.wait_until(|s| {
        picked(s)
            .first()
            .is_some_and(|r| r.starts_with("All Inboxes"))
    })
    .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| picker(s).is_empty()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(300));
    let screen = t.screen();
    assert_eq!(
        selected_subject(&screen).as_deref(),
        Some("Bravo notes"),
        "{screen}"
    );
    quit(t);
}

// Each Account idles on its own Inbox, so mail to either shows at once.
#[test]
fn all_inboxes_shows_new_mail_to_each_account_live() {
    let two = two();
    let mut t = postal(&two);
    t.wait_until(|s| s.contains("Alpha news") && s.contains("Bravo notes"))
        .unwrap();
    wait_for(|| two.first.commands().iter().any(|c| c == "IDLE"));
    wait_for(|| two.second.commands().iter().any(|c| c == "IDLE"));
    two.second.deliver(FakeMessage::new(
        "Dave",
        "Delta report",
        "2024-03-04T09:00:00Z",
    ));
    t.wait_until(|s| s.contains("Delta report")).unwrap();
    two.first.deliver(FakeMessage::new(
        "Erin",
        "Echo minutes",
        "2024-03-05T09:00:00Z",
    ));
    t.wait_until(|s| s.contains("Echo minutes") && s.contains("Delta report"))
        .unwrap();
    quit(t);
}

#[test]
fn compose_in_all_inboxes_goes_out_from_the_account_of_the_selected_thread() {
    let two = two();
    let mut t = sending_postal(&two);
    t.wait_until(|s| s.contains("Alpha news") && s.contains("Bravo notes"))
        .unwrap();
    // Bravo notes, the second Account's, is the second row.
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| s.contains("Body of Bravo notes")).unwrap();
    t.send(Key::Char('c')).unwrap();
    wait_for(|| two.smtp.1.received().len() == 1);
    assert_eq!(two.smtp.1.received()[0].mail_from, OTHER);
    assert!(two.smtp.0.received().is_empty());
    quit(t);
}

/// Message `n` of one Account, `n` hours and `minutes` after the epoch.
// Every Account flushes the Outbox as its sync starts: a Message naming
// one is left by the rest, though only its own server can take it now.
#[test]
fn a_message_waiting_for_its_account_is_left_by_the_other() {
    let two = two();
    two.smtp.1.down();
    let mut t = sending_postal(&two);
    t.wait_until(|s| s.contains("Alpha news") && s.contains("Bravo notes"))
        .unwrap();
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| s.contains("Body of Bravo notes")).unwrap();
    t.send(Key::Char('c')).unwrap();
    t.wait_until(|s| s.contains("1 outbox")).unwrap();
    quit(t);

    let idles = |server: &FakeImap| server.commands().iter().filter(|c| *c == "IDLE").count();
    let before = idles(&two.first);
    let t = postal(&two);
    wait_for(|| idles(&two.first) > before);
    quit(t);
    assert!(two.smtp.0.received().is_empty());
}

fn hourly(account: &str, n: i64, minutes: i64) -> FakeMessage {
    let date = chrono::DateTime::UNIX_EPOCH
        + chrono::Duration::hours(n)
        + chrono::Duration::minutes(minutes);
    let subject = format!("{account} {n}");
    FakeMessage::new("Sender", &subject, &date.to_rfc3339()).body(FakeBody::plain(&subject))
}

/// The Preview's title: the selection's place in the Message List.
fn place(t: &mut Terminal, place: &str) {
    t.wait_until(|s| s.row_text(0).contains(&format!(" {place} ")))
        .unwrap();
}

// A row below an Account's cache edge would hide that Account's own
// older mail, not yet fetched; each Backfill goes to the Account whose
// edge stops the list, until no Account has older mail.
#[test]
fn all_inboxes_ends_at_the_latest_cache_edge_until_a_backfill_lowers_it() {
    let first = (1..=600).map(|n| hourly("First", n, 0)).collect();
    // One below the first Account's first window of 500, one above it.
    let second = vec![hourly("Second", 50, 30), hourly("Second", 700, 0)];
    let two = two_with(first, second);
    let mut t = postal(&two);
    // The first's 500 newest, from hour 101, and the second's from hour 700.
    place(&mut t, "1/501");
    wait_for(|| two.first.commands().iter().any(|c| c == "IDLE"));
    wait_for(|| two.second.commands().iter().any(|c| c == "IDLE"));
    t.send(Key::Char('G')).unwrap();
    // The first's backfill reaches its oldest, the second's finds none older.
    t.wait_until(|s| s.row_text(0).contains("/602 ")).unwrap();
    t.send(Key::Char('G')).unwrap();
    place(&mut t, "602/602");
    t.wait_until(|s| s.contains("First 1\u{20}")).unwrap();
    quit(t);
}

// An Inbox cached whole at the last resync stopped the list on every
// start until its Backfill answered, hiding the other Account's mail.
#[test]
fn a_wholly_cached_inbox_sets_no_edge_on_the_next_start() {
    let first = (1..=3).map(|n| hourly("First", n, 0)).collect();
    let two = two_with(first, vec![hourly("Second", 5, 0)]);
    let t = postal(&two);
    wait_for(|| two.first.commands().iter().any(|c| c == "IDLE"));
    wait_for(|| two.second.commands().iter().any(|c| c == "IDLE"));
    quit(t);

    two.second.fail(Outage::Offline);
    let mut t = postal(&two);
    place(&mut t, "1/4");
    quit(t);
}

#[test]
fn a_folder_of_the_second_account_marks_read_there() {
    let two = two();
    let mut t = postal(&two);
    second_inbox(&mut t);
    t.wait_until(|s| s.contains("Body of Bravo notes")).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| !s.contains("enter read")).unwrap();
    wait_for(|| two.second.seen("INBOX", two.bravo));
    assert!(
        !two.first.commands().iter().any(|c| c.contains("STORE")),
        "{:?}",
        two.first.commands()
    );
    quit(t);
}

#[test]
fn with_one_account_no_header_names_it() {
    let server = FakeImap::start(vec![
        FakeMessage::new("Alice", "Alpha news", "2024-03-02T09:00:00Z")
            .body(FakeBody::plain("Body of Alpha news")),
    ]);
    let home = Home::for_server(&server);
    let mut t = home
        .terminal()
        .size(120, 30)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    let screen = t
        .snapshot_after(|s| s.contains("Body of Alpha news"))
        .unwrap();
    assert!(!screen.contains("Account"), "{screen:?}");
    t.send(Key::Enter).unwrap();
    let screen = t
        .snapshot_after(|s| !s.contains("enter read") && s.contains("Body of Alpha news"))
        .unwrap();
    assert!(!screen.contains("Account"), "{screen:?}");
    quit(t);
}

// With several Accounts, `postal folder list` heads each one's Folders.
#[test]
fn folder_list_heads_the_folders_of_each_account() {
    let two = two();
    two.first.add_folder("[Gmail]/Trash", &["\\Trash"], vec![]);
    let mut t = postal(&two);
    t.wait_until(|s| s.contains("Alpha news") && s.contains("Bravo notes"))
        .unwrap();
    t.send(Key::Char('f')).unwrap();
    // A Trash for each: either Account may be the last to list its Folders.
    let trashes = |s: &Screen| picked(s).iter().filter(|r| r.starts_with("Trash")).count();
    t.wait_until(|s| trashes(s) == 2).unwrap();
    quit(t);

    let output = two
        .home
        .command(env!("CARGO_BIN_EXE_postal"))
        .args(["folder", "list"])
        .output()
        .unwrap();
    let table = String::from_utf8(output.stdout).unwrap();
    // Counts arrive as each Folder is counted; the names and roles do not move.
    let names: Vec<_> = table
        .lines()
        .map(|l| l.split("  ").next().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            EMAIL,
            "INBOX (Inbox)",
            "[Gmail]/Trash (Trash)",
            "",
            OTHER,
            "INBOX (Inbox)",
            "Sent Messages (Sent)",
            "Drafts",
            "Archive",
            "Junk (Spam)",
            "Deleted Messages (Trash)",
        ],
        "{table}"
    );
}

#[test]
fn a_delete_goes_to_the_trash_of_the_messages_account() {
    let two = two();
    let mut t = postal(&two);
    second_inbox(&mut t);
    t.send(Key::Backspace).unwrap();
    wait_for(|| two.second.subjects("Deleted Messages") == ["Bravo notes"]);
    assert_eq!(two.first.subjects("INBOX"), ["Alpha news"]);

    t.send(Key::Char('u')).unwrap();
    wait_for(|| two.second.subjects("INBOX") == ["Bravo notes"]);
    quit(t);
}

// A Pick of each Account's Thread moves each to its own Account's Trash,
// and one Undo brings both back.
#[test]
fn picks_across_accounts_go_to_each_trash_and_back_in_one_undo() {
    let two = two();
    two.first.add_folder("[Gmail]/Trash", &["\\Trash"], vec![]);
    let mut t = postal(&two);
    t.wait_until(|s| s.contains("Alpha news") && s.contains("Bravo notes"))
        .unwrap();
    // Either Account's row may hold the selection as the other's arrives.
    t.send_str("gJ").unwrap();
    t.wait_until(|s| s.contains("2 picked")).unwrap();
    t.send(Key::Char('m')).unwrap();
    t.wait_until(|s| s.contains("pick one Account's Threads to move"))
        .unwrap();

    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| s.contains("2 deleted · u to undo"))
        .unwrap();
    wait_for(|| two.first.subjects("[Gmail]/Trash") == ["Alpha news"]);
    wait_for(|| two.second.subjects("Deleted Messages") == ["Bravo notes"]);

    t.send(Key::Char('u')).unwrap();
    wait_for(|| two.first.subjects("INBOX") == ["Alpha news"]);
    wait_for(|| two.second.subjects("INBOX") == ["Bravo notes"]);
    quit(t);
}

#[test]
fn a_search_matches_the_messages_of_every_account() {
    let two = two();
    let mut t = postal(&two);
    t.wait_until(|s| s.contains("Alpha news")).unwrap();
    // The second Account's rows are in the Cache once its Inbox is.
    t.send(Key::Char('f')).unwrap();
    t.wait_until(both_listed).unwrap();
    t.send(Key::Esc).unwrap();
    // A key read with `Esc` in one go is taken for Alt and the Esc is lost.
    t.wait_until(|s| picker(s).is_empty()).unwrap();
    t.send(Key::Char('/')).unwrap();
    t.send_str("bravo").unwrap();
    t.wait_until(|s| s.contains("Bravo notes") && !s.contains("Alpha news"))
        .unwrap();
    quit(t);
}

/// Picks the two `matches` of `query`, which leaves `other` out, and
/// deletes them; the hint line after.
fn delete_two_matches(two: &Two, query: &str, matches: [&str; 2], other: &str) -> String {
    let mut t = postal(two);
    t.wait_until(|s| matches.iter().all(|m| s.contains(m)))
        .unwrap();
    t.send(Key::Char('f')).unwrap();
    t.wait_until(both_listed).unwrap();
    t.send(Key::Esc).unwrap();
    t.wait_until(|s| picker(s).is_empty()).unwrap();
    t.send(Key::Char('/')).unwrap();
    t.send_str(query).unwrap();
    t.wait_until(|s| !s.contains(other)).unwrap();
    t.send(Key::Enter).unwrap();
    t.send_str("gJ").unwrap();
    t.wait_until(|s| s.contains("2 picked")).unwrap();
    t.send(Key::Backspace).unwrap();
    let screen = t
        .snapshot_after(|s| s.contains("deleted · u to undo"))
        .unwrap();
    quit(t);
    screen.row_text(screen.rows() - 1)
}

// A Message of the other Account under the same root, or read by the
// rowid of a Message without one, is no match and stays; the second
// Account wants a root alone.
#[test]
fn a_delete_of_matches_takes_no_thread_of_the_other_account_by_its_root() {
    let first = FakeImap::start(vec![
        FakeMessage::new("Alice", "Alpha plans", "2024-03-02T09:00:00Z")
            .message_id("<plans@example.com>"),
        FakeMessage::new("Alice", "Bravo memo", "2024-02-28T09:00:00Z"),
    ]);
    first.without_gmail();
    first.add_folder("Trash", &["\\Trash"], vec![]);
    let second = FakeImap::start(vec![
        FakeMessage::new("Bob", "Bravo notes", "2024-03-01T09:00:00Z")
            .message_id("<plans@example.com>"),
    ]);
    second.as_icloud();
    let two = two_on(first, second);

    let hint = delete_two_matches(&two, "bravo", ["Bravo notes", "Bravo memo"], "Alpha plans");
    assert!(hint.contains("2 deleted"), "{hint}");
    wait_for(|| two.second.subjects("Deleted Messages") == ["Bravo notes"]);
    wait_for(|| two.first.subjects("Trash") == ["Bravo memo"]);
    assert_eq!(two.first.subjects("INBOX"), ["Alpha plans"]);
}

// Gmail Thread IDs are each Account's own, and two may be equal.
#[test]
fn a_delete_of_matches_takes_no_thread_of_the_other_account_by_its_gmail_id() {
    let first = FakeImap::start(vec![
        FakeMessage::new("Alice", "Alpha news", "2024-03-02T09:00:00Z"),
        FakeMessage::new("Alice", "Alpha memo", "2024-03-01T09:00:00Z"),
    ]);
    first.add_folder("[Gmail]/Trash", &["\\Trash"], vec![]);
    let second = FakeImap::start(vec![FakeMessage::new(
        "Bob",
        "Bravo notes",
        "2024-02-28T09:00:00Z",
    )]);
    second.add_folder("[Gmail]/Trash", &["\\Trash"], vec![]);
    let two = two_on(first, second);

    let hint = delete_two_matches(&two, "alpha", ["Alpha news", "Alpha memo"], "Bravo notes");
    assert!(hint.contains("2 deleted"), "{hint}");
    wait_for(|| two.first.subjects("[Gmail]/Trash").len() == 2);
    assert_eq!(two.second.subjects("INBOX"), ["Bravo notes"]);
}

#[test]
fn compose_and_reply_go_out_from_the_account_of_the_shown_folder() {
    let two = two();
    let mut t = sending_postal(&two);
    second_inbox(&mut t);
    for (sent, key) in [(1, 'c'), (2, 'r')] {
        t.send(Key::Char(key)).unwrap();
        // The first Send's Toast may still show while the second goes out.
        wait_for(|| two.smtp.1.received().len() == sent);
    }

    let received = two.smtp.1.received();
    assert_eq!(received.len(), 2, "{received:?}");
    assert!(
        received.iter().all(|r| r.mail_from == OTHER),
        "{received:?}"
    );
    assert!(two.smtp.0.received().is_empty());
    // The answered Message is flagged on the server it reached.
    wait_for(|| two.second.answered("INBOX", two.bravo));
    quit(t);
}

#[test]
fn a_draft_of_an_account_gone_from_the_config_sends_from_the_first() {
    let two = two();
    let mut t = postal(&two);
    second_inbox(&mut t);
    t.send(Key::Char('c')).unwrap();
    t.wait_until(saved).unwrap();
    quit(t);

    let config = fs::read_to_string(two.home.config_path()).unwrap();
    let (first, _) = config.split_once("[[account]]").unwrap();
    fs::write(two.home.config_path(), first).unwrap();
    let mut t = postal(&two);
    t.wait_until(|s| s.contains("Alpha news")).unwrap();
    t.send(Key::Char('f')).unwrap();
    t.send_str("local").unwrap();
    t.wait_until(|s| picked(s).first().is_some_and(|f| f == "Local Drafts"))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains(" Local Drafts ") && s.contains("Plans"))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains(" Draft ") && s.contains(EMAIL))
        .unwrap();
    t.send(Key::Char('y')).unwrap();
    // Queued for an Account no longer run, it would wait in the Outbox.
    wait_for(|| two.smtp.0.received().len() == 1);
    quit(t);
}

#[test]
fn local_drafts_names_the_sender_of_each_draft() {
    let two = two();
    let mut t = postal(&two);
    second_inbox(&mut t);
    t.send(Key::Char('c')).unwrap();
    t.wait_until(saved).unwrap();
    t.send(Key::Char('f')).unwrap();
    t.wait_until(both_listed).unwrap();
    t.send_str("local").unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains(" Local Drafts ") && s.contains(OTHER) && s.contains("Plans"))
        .unwrap();
    quit(t);
}

#[test]
fn the_status_names_the_account_in_the_worst_state() {
    let two = two();
    two.second.fail(Outage::Offline);
    let mut t = postal(&two);
    t.wait_until(|s| s.contains("Alpha news") && s.contains(&format!("{OTHER} · offline")))
        .unwrap();
    quit(t);
}

// One Account's sync under way is no news worth its address: only a
// state the user must act on names the Account.
#[test]
fn a_sync_names_no_account_and_ends_in_updated_just_now() {
    let two = two();
    two.second.stall(Stall::Fetch);
    let mut t = two
        .home
        .terminal()
        .size(120, 30)
        .env("POSTAL_FRESH", "10")
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    let screen = t
        .snapshot_after(|s| hint_line(s).contains("syncing 0/1"))
        .unwrap();
    assert!(!hint_line(&screen).contains(OTHER), "{screen}");
    two.second.release();
    t.wait_until(|s| hint_line(s).contains("updated just now"))
        .unwrap();
    quit(t);
}

#[test]
fn esc_on_a_lost_secret_runs_without_that_account() {
    let two = two();
    fs::remove_file(two.home.secret_path_of(OTHER)).unwrap();
    let mut t = postal(&two);
    t.wait_until(|s| s.contains(&format!("Sign in to iCloud as {OTHER}")))
        .unwrap();
    t.send(Key::Esc).unwrap();
    t.wait_until(|s| s.contains("Alpha news")).unwrap();
    t.send(Key::Char('f')).unwrap();
    let screen = t
        .snapshot_after(|s| picked(s).iter().any(|r| r == "Local Drafts"))
        .unwrap();
    assert!(!picked(&screen).iter().any(|r| r == OTHER), "{screen:?}");
    assert_eq!(two.second.commands(), Vec::<String>::new());
    quit(t);
}

// An Account left out for its lost secret is still listed in Settings:
// `L` there must reach its sign-in, not do nothing.
#[test]
fn l_in_settings_offers_the_sign_in_of_an_account_left_out() {
    let two = two();
    fs::remove_file(two.home.secret_path_of(OTHER)).unwrap();
    let mut t = postal(&two);
    let sign_in = format!("Sign in to iCloud as {OTHER}");
    t.wait_until(|s| s.contains(&sign_in)).unwrap();
    t.send(Key::Esc).unwrap();
    t.wait_until(|s| s.contains("Alpha news")).unwrap();
    t.send(Key::Char(',')).unwrap();
    t.wait_until(|s| s.contains("L sign in")).unwrap();
    t.send(Key::Char('j')).unwrap();
    t.send(Key::Char('j')).unwrap();
    t.send(Key::Char('L')).unwrap();
    t.wait_until(|s| s.contains(&sign_in)).unwrap();
    t.send(Key::Esc).unwrap();
    t.wait_until(|s| s.contains("Alpha news")).unwrap();
    quit(t);
}
