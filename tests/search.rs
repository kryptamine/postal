//! Search: `/` narrows the Message List to the Messages of every cached
//! Folder with words starting with the Query's, best match first, typed in
//! the hint line.

use crate::support;

use std::{thread, time::Duration};

use support::{
    escape,
    fake_imap::{EMAIL, FakeImap, Stall},
    home::Home,
    postal,
    screen::{hint_line, list},
    search::{above, message, messages, quit, ready, selected_subject, show, wait_selected},
    wait_for,
};
use termlens::{Color, Key, Screen, Terminal};

#[test]
fn a_query_narrows_the_list_best_match_first_and_the_preview_follows() {
    let server = FakeImap::start(messages());
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Char('/')).unwrap();
    t.send_str("pay").unwrap();
    let screen = t
        .snapshot_after(|s| !list(s).contains("Holiday") && s.contains("Please pay by Friday"))
        .unwrap();
    // `pay` after a space in Alice's Snippet beats Carol's after a hyphen,
    // though Carol's Message is newer.
    assert!(
        above(&screen, "Invoice 1042", "Quarterly report"),
        "{screen}"
    );
    for gone in ["Lunch", "Weekly digest"] {
        assert!(!list(&screen).contains(gone), "{gone}: {screen}");
    }

    assert_eq!(selected_subject(&screen).as_deref(), Some("Invoice 1042"));
    assert!(
        hint_line(&screen).trim_start().starts_with("/pay"),
        "{screen}"
    );

    // `^j` arrives as `\n`, which a raw terminal must not read as Enter.
    t.send(Key::Ctrl('j')).unwrap();
    let screen = wait_selected(&mut t, "Quarterly report");
    assert!(screen.contains("Pages and a yearly summary"), "{screen}");
    let row = (0..screen.rows())
        .find(|&row| screen.row_text(row).contains("Please pay by"))
        .unwrap();
    let text = screen.row_text(row);
    let col = u16::try_from(text.split_once("pay by").unwrap().0.chars().count()).unwrap();
    for offset in 0..3 {
        let style = screen.cell(row, col + offset).unwrap().style();
        assert!(
            style.bold && style.fg == Color::Indexed(2),
            "{offset}: {style:?}"
        );
    }

    t.send(Key::Ctrl('k')).unwrap();
    wait_selected(&mut t, "Invoice 1042");

    // Enter keeps the Query; the list keys work on the matches.
    t.send(Key::Enter).unwrap();
    let screen = t
        .snapshot_after(|s| hint_line(s).contains("search"))
        .unwrap();
    assert!(hint_line(&screen).contains("/pay"), "{screen}");
    t.send(Key::Char('j')).unwrap();
    wait_selected(&mut t, "Quarterly report");
    t.send(Key::Char('j')).unwrap();
    wait_selected(&mut t, "Quarterly report");

    // Esc ends the Search on the Message selected in it.
    t.send(Key::Esc).unwrap();
    let screen = t
        .snapshot_after(|s| list(s).contains("Holiday photos"))
        .unwrap();
    assert_eq!(
        selected_subject(&screen).as_deref(),
        Some("Quarterly report")
    );
    assert!(!hint_line(&screen).contains("/pay"), "{screen}");
    quit(t);
}

#[test]
fn escape_while_typing_restores_the_selection_held_before_the_search() {
    let server = FakeImap::start(messages());
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    t.send(Key::Char('j')).unwrap();
    t.send(Key::Char('j')).unwrap();
    wait_selected(&mut t, "Lunch");

    t.send(Key::Char('/')).unwrap();
    t.send_str("pay").unwrap();
    wait_selected(&mut t, "Invoice 1042");
    t.send(Key::Esc).unwrap();
    let screen = wait_selected(&mut t, "Lunch");
    assert!(list(&screen).contains("Holiday photos"), "{screen}");
    assert!(screen.contains("The invoice is attached"), "{screen}");

    // `/` on a kept Query edits it; Esc then comes back to that `/`.
    t.send(Key::Char('/')).unwrap();
    t.send_str("pay").unwrap();
    t.send(Key::Enter).unwrap();
    t.send(Key::Char('j')).unwrap();
    wait_selected(&mut t, "Quarterly report");
    t.send(Key::Char('/')).unwrap();
    t.send(Key::Char('s')).unwrap();
    t.wait_until(|s| hint_line(s).contains("/pays")).unwrap();
    t.send(Key::Esc).unwrap();
    let screen = t
        .snapshot_after(|s| list(s).contains("Holiday photos"))
        .unwrap();
    assert_eq!(
        selected_subject(&screen).as_deref(),
        Some("Quarterly report")
    );
    quit(t);
}

#[test]
fn a_query_matching_nothing_says_so_and_leaves_the_preview_empty() {
    let server = FakeImap::start(messages());
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Char('/')).unwrap();
    t.send_str("zqx").unwrap();
    let screen = t.snapshot_after(|s| s.contains("no matches")).unwrap();
    assert!(!screen.contains("From "), "{screen}");
    assert!(!screen.contains("Loading"), "{screen}");

    // `^u` empties the Query, over its binding to scroll the Preview: the
    // whole list again, newest first.
    t.send(Key::Ctrl('u')).unwrap();

    let screen = wait_selected(&mut t, "Quarterly report");
    assert!(
        above(&screen, "Quarterly report", "Invoice 1042"),
        "{screen}"
    );
    assert!(above(&screen, "Invoice 1042", "Lunch"), "{screen}");
    quit(t);
}

#[test]
fn an_uppercase_letter_makes_the_query_case_sensitive() {
    let server = FakeImap::start(messages());
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Char('/')).unwrap();
    t.send_str("inv").unwrap();
    // The unfiltered list has Lunch and Invoice too: Holiday gone is the query.
    t.wait_until(|s| {
        let list = list(s);
        list.contains("Lunch") && list.contains("Invoice") && !list.contains("Holiday")
    })
    .unwrap();

    t.send(Key::Backspace).unwrap();
    t.send(Key::Backspace).unwrap();
    t.send(Key::Backspace).unwrap();
    t.send_str("Inv").unwrap();
    let screen = t
        .snapshot_after(|s| !list(s).contains("Lunch") && list(s).contains("Invoice"))
        .unwrap();
    assert!(!list(&screen).contains("Holiday"), "{screen}");
    quit(t);
}

#[test]
fn a_tie_goes_to_the_newer_message() {
    let server = FakeImap::start(messages());
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Char('/')).unwrap();
    t.send_str("digest").unwrap();
    let screen = t
        .snapshot_after(|s| !list(s).contains("Lunch") && list(s).contains("Edition 1"))
        .unwrap();
    assert!(above(&screen, "Edition 2", "Edition 1"), "{screen}");
    quit(t);
}

#[test]
fn a_new_message_that_matches_joins_the_results_and_the_selection_stays() {
    let server = FakeImap::start(messages());
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Char('/')).unwrap();
    t.send_str("pay").unwrap();
    wait_selected(&mut t, "Invoice 1042");
    t.send(Key::Ctrl('j')).unwrap();
    wait_selected(&mut t, "Quarterly report");

    server.deliver(message("Frank", "Hello", "2024-06-02T00:00:00Z", "Hi"));
    server.deliver(message(
        "Erin",
        "Payslip",
        "2024-06-01T00:00:00Z",
        "For May",
    ));
    let screen = t.snapshot_after(|s| list(s).contains("Payslip")).unwrap();
    assert!(!list(&screen).contains("Hello"), "{screen}");
    assert_eq!(
        selected_subject(&screen).as_deref(),
        Some("Quarterly report")
    );
    // Still typing: the Query takes the next character.
    t.send(Key::Char('s')).unwrap();
    let screen = t.snapshot_after(|s| !list(s).contains("Invoice")).unwrap();
    assert!(hint_line(&screen).contains("/pays"), "{screen}");
    assert_eq!(selected_subject(&screen).as_deref(), Some("Payslip"));
    quit(t);
}

/// Gmail, with each Folder opened once so the Cache holds it: Sent holds a
/// booking too far down to be fetched, Trash a refund, and All Mail a copy
/// of every Message but the refund.
fn gmail(server: &FakeImap, home: &Home) -> Terminal {
    server.add_folder(
        "[Gmail]/Sent Mail",
        &["\\Sent"],
        vec![
            message("Me", "Flight booking", "2024-01-02T09:00:00Z", "Seat 14A"),
            message("Me", "Dentist", "2024-01-03T09:00:00Z", "Tuesday"),
            message("Me", "Gym", "2024-01-05T09:00:00Z", "Mondays"),
            message("Me", "Rent", "2024-01-06T09:00:00Z", "Paid"),
        ],
    );
    server.add_folder(
        "[Gmail]/Trash",
        &["\\Trash"],
        vec![message(
            "Eve",
            "Flight refund",
            "2024-01-04T09:00:00Z",
            "Sorry",
        )],
    );
    server.add_all_mail("[Gmail]/All Mail");
    let mut t = ready(server, home);
    show(&mut t, "sent", " Sent · ", "Rent");
    show(&mut t, "trash", " Trash · ", "Flight refund");
    show(&mut t, "all", " All Mail · ", "Flight booking");
    show(&mut t, "inbox", " Inbox · ", "Holiday photos");
    t
}

fn body_cached(home: &Home, subject: &str) -> bool {
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    cache
        .query_row(
            "SELECT count(*) FROM body JOIN message ON message.body_key = body.key
             WHERE message.subject = ?1",
            [subject],
            |row| row.get::<_, i64>(0),
        )
        .unwrap()
        > 0
}

#[test]
fn a_search_finds_messages_in_every_cached_folder_but_trash() {
    let server = FakeImap::start(messages());
    let home = Home::for_server(&server);
    let mut t = gmail(&server, &home);

    assert!(!body_cached(&home, "Flight booking"));
    t.send(Key::Char('/')).unwrap();
    t.send_str("flight").unwrap();
    // Its body is asked of Sent, not of the shown Inbox; the Snippet in the
    // list can show the text before the cursor reaches it.
    let screen = t
        .snapshot_after(|s| {
            s.contains("Seat 14A") && selected_subject(s).as_deref() == Some("Flight booking")
        })
        .unwrap();
    assert!(!list(&screen).contains("Flight refund"), "{screen}");
    assert_eq!(
        list(&screen).matches("Flight booking").count(),
        1,
        "{screen}"
    );

    // A Message in the Inbox and All Mail is one match.
    for _ in 0.."flight".len() {
        t.send(Key::Backspace).unwrap();
    }

    t.send_str("1042").unwrap();
    let screen = t
        .snapshot_after(|s| !list(s).contains("Holiday") && list(s).contains("Invoice 1042"))
        .unwrap();
    assert_eq!(list(&screen).matches("Invoice 1042").count(), 1, "{screen}");
    quit(t);
}

// A match's Thread in Reading spans Folders: the cursor's body is asked
// of its own Folder, not of the next unfolded Message's.
#[test]
fn reading_a_match_fetches_the_cursor_s_body_from_its_folder() {
    let mut inbox = messages();
    inbox.push(
        message("Bob", "Re: Trip", "2024-06-03T09:00:00Z", "Count me in")
            .in_thread(9)
            .unread(),
    );
    let server = FakeImap::start(inbox);
    let mut sent = vec![
        message("Me", "Trip", "2023-01-01T09:00:00Z", "Shall we go?")
            .in_thread(9)
            .unread(),
    ];
    // Newer ones, so the Preview of Sent never fetches the Trip's body.
    for day in 1..=5 {
        let date = format!("2024-02-{day:02}T09:00:00Z");
        sent.push(message("Me", &format!("Note {day}"), &date, "Noted"));
    }

    server.add_folder("[Gmail]/Sent Mail", &["\\Sent"], sent);
    server.stall(Stall::Index);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    show(&mut t, "sent", " Sent · ", "Note 5");
    show(&mut t, "inbox", " Inbox · ", "Holiday photos");

    t.send(Key::Char('/')).unwrap();
    t.send_str("trip").unwrap();
    // The card reads `Trip`, the Thread's subject, once Sent's row joins it.
    t.wait_until(|s| s.contains("Subject Re: Trip") && !list(s).contains("Holiday photos"))
        .unwrap();
    // The first ends the Query, the second reads.
    t.send(Key::Enter).unwrap();
    t.send(Key::Enter).unwrap();
    // The body index may hold the connection the body is asked on.
    server.release();
    t.wait_until(|s| {
        s.contains(" 1/2 ") && s.contains("Shall we go?") && s.contains("Count me in")
    })
    .unwrap();
    quit(t);
}

#[test]
fn ending_a_search_on_a_match_elsewhere_stays_in_the_shown_folder() {
    let server = FakeImap::start(messages());
    let home = Home::for_server(&server);
    let mut t = gmail(&server, &home);
    t.send(Key::Char('j')).unwrap();
    t.send(Key::Char('j')).unwrap();
    wait_selected(&mut t, "Lunch");

    t.send(Key::Char('/')).unwrap();
    t.send_str("seat").unwrap();
    wait_selected(&mut t, "Flight booking");
    t.send(Key::Enter).unwrap();
    t.send(Key::Esc).unwrap();
    // The Inbox lacks the match's Thread: back where `/` was pressed.
    let screen = t
        .snapshot_after(|s| list(s).contains("Holiday photos"))
        .unwrap();
    assert!(screen.row_text(0).contains(" Inbox · "), "{screen}");
    assert_eq!(selected_subject(&screen).as_deref(), Some("Lunch"));
    quit(t);
}

// Archive, then Bills, then the Inbox: each Message's copies are read in
// that order, and those after the first must be weighed against its own
// best so far, not Invoice 1042's, read before them.
#[test]
fn a_match_in_three_folders_is_read_from_the_shown_one() {
    let server = FakeImap::start(messages());
    server.add_all_mail("Archive");
    server.add_all_mail("Bills");
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    // Both list as All Mail, by the role they share.
    show(&mut t, "archive", " All Mail · ", "Quarterly report");
    server.clear_commands();
    show(&mut t, "bills", " All Mail · ", "Quarterly report");
    wait_for(|| {
        let commands = server.commands();
        let opened = commands.iter().position(|c| c == "SELECT \"Bills\"");
        opened.is_some_and(|at| commands[at..].iter().any(|c| c == "IDLE"))
    });

    t.send(Key::Char('/')).unwrap();
    t.send_str("invoice").unwrap();
    wait_selected(&mut t, "Invoice 1042");
    t.send(Key::Ctrl('j')).unwrap();
    wait_selected(&mut t, "Lunch");

    t.send(Key::Enter).unwrap();
    server.clear_commands();
    t.send(Key::Char('U')).unwrap();
    wait_for(|| server.commands().iter().any(|c| c.starts_with("UID STORE")));
    let commands = server.commands();
    assert!(
        !commands.iter().any(|c| c.starts_with("SELECT")),
        "{commands:?}"
    );
    quit(t);
}

#[test]
fn a_query_finds_a_sent_message_by_its_recipients_and_no_other() {
    let mut inbox = messages();
    inbox.push(
        message("Me", "Contract", "2024-02-01T09:00:00Z", "Signed copy")
            .sent_by_me()
            // Петр Новак, as an encoded word.
            .to(
                "=?UTF-8?B?0J/QtdGC0YAg0J3QvtCy0LDQug==?=",
                "p.novak@example.org",
            )
            .cc("Olga Smirnova", "olga@example.org"),
    );
    // A recipient of mail someone else sent is no way to find it.
    inbox.push(
        message("Erin", "Agenda", "2024-02-02T09:00:00Z", "For Monday")
            .to("Petr Novak", "p.novak@example.org"),
    );
    let server = FakeImap::start(inbox);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Char('/')).unwrap();
    for query in ["петр", "p.novak", "smirnova"] {
        t.send_str(query).unwrap();
        let screen = t
            .snapshot_after(|s| !list(s).contains("Holiday") && hint_line(s).contains(query))
            .unwrap();
        assert_eq!(selected_subject(&screen).as_deref(), Some("Contract"));
        assert!(!list(&screen).contains("Agenda"), "{screen}");
        for _ in query.chars() {
            t.send(Key::Backspace).unwrap();
        }

        // Carol's matches none: the list is whole again.
        t.wait_until(|s| list(s).contains("Quarterly")).unwrap();
    }

    quit(t);
}

// Each word ranks on its own: as one run of letters, `DraftReport` would
// fail the case on a card that has both words the other way round.
#[test]
fn the_words_of_a_query_rank_in_any_order() {
    let server = FakeImap::start(vec![
        message(
            "Ada",
            "Report Draft",
            "2024-03-02T09:00:00Z",
            "Notes on the report",
        ),
        message("Bob", "Lunch", "2024-03-01T09:00:00Z", "Noon?"),
    ]);
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Notes on the report") && s.contains("Noon?"))
        .unwrap();

    t.send(Key::Char('/')).unwrap();
    t.send_str("Draft Report").unwrap();
    let screen = t
        .snapshot_after(|s| {
            hint_line(s).contains("Draft Report")
                && !list(s).contains("Lunch")
                && (list(s).contains("Report Draft") || s.contains("no matches"))
        })
        .unwrap();
    assert!(list(&screen).contains("Report Draft"), "{screen}");
    quit(t);
}

#[test]
fn a_query_matching_only_inside_a_word_finds_nothing() {
    let server = FakeImap::start(messages());
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    // The price of a word index: `voice` no longer finds the invoices.
    t.send(Key::Char('/')).unwrap();
    t.send_str("voice").unwrap();
    let screen = t.snapshot_after(|s| s.contains("no matches")).unwrap();
    assert!(!list(&screen).contains("Invoice"), "{screen}");
    quit(t);
}

#[test]
fn a_message_deleted_while_a_search_is_open_leaves_the_results() {
    let server = FakeImap::start(messages());
    // Without a Trash the Delete is taken back, and the row returns.
    server.add_folder("[Gmail]/Trash", &["\\Trash"], Vec::new());
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Char('/')).unwrap();
    t.send_str("pay").unwrap();
    // A match found later in the bodies joins the results and can move the
    // cursor's row: delete only once both are in.
    t.wait_until(|s| list(s).contains("Quarterly report"))
        .unwrap();
    wait_selected(&mut t, "Invoice 1042");
    t.send(Key::Enter).unwrap();
    t.send(Key::Backspace).unwrap();
    let screen = t
        .snapshot_after(|s| !list(s).contains("Invoice 1042"))
        .unwrap();
    assert_eq!(
        selected_subject(&screen).as_deref(),
        Some("Quarterly report")
    );
    assert!(hint_line(&screen).contains("/pay"), "{screen}");
    quit(t);
}

/// A Search reads this many candidates at most.
const LIMIT: u32 = 500;

#[test]
fn a_query_matching_more_than_a_search_reads_says_so() {
    let server = FakeImap::start(messages());
    server.add_folder("Lists", &[], vec![]);
    let home = Home::for_server(&server);
    quit(ready(&server, &home));

    // Written straight into the Cache: no sync caches this many in a test.
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    cache
        .execute(
            "INSERT OR IGNORE INTO mailbox (account, name) VALUES (?1, 'Lists')",
            [EMAIL.to_lowercase()],
        )
        .unwrap();
    for uid in 1..=LIMIT {
        cache
            .execute(
                "INSERT INTO message (account, mailbox, uid, body_key, received,
                   received_offset, unread, answered, sender, from_line, to_line, subject,
                   from_me, snippet, attachments)
                 VALUES (?1, 'Lists', ?2, ?2, 1600000000 + ?2, 0, 0, 0, 'List', '', '',
                   'Daily digest', 0, '', '')",
                rusqlite::params![EMAIL.to_lowercase(), uid],
            )
            .unwrap();
    }

    drop(cache);
    let mut t = ready(&server, &home);
    t.send(Key::Char('/')).unwrap();
    t.send_str("digest").unwrap();
    let screen = t
        .snapshot_after(|s| hint_line(s).contains("type more"))
        .unwrap();
    assert!(hint_line(&screen).contains("newest 500"), "{screen}");

    for _ in 0.."digest".len() {
        t.send(Key::Backspace).unwrap();
    }

    t.send_str("weekly").unwrap();
    let screen = t
        .snapshot_after(|s| hint_line(s).contains("/weekly") && list(s).contains("Edition 2"))
        .unwrap();
    assert!(!hint_line(&screen).contains("type more"), "{screen}");
    quit(t);
}

/// Digests beside the Inbox's two: one in Trash, one in Spam, and a refund
/// only Trash holds.
fn binned(server: &FakeImap) {
    server.add_folder(
        "Trash",
        &["\\Trash"],
        vec![
            message("News", "Old digest", "2023-10-01T09:00:00Z", "Edition 0"),
            message("Eve", "Flight refund", "2024-01-04T09:00:00Z", "Sorry"),
        ],
    );
    let prize = message(
        "Spammer",
        "Prize digest",
        "2023-10-02T09:00:00Z",
        "Claim it",
    );
    server.add_folder("Junk", &["\\Junk"], vec![prize]);
}

// A deleted Message must not look lost: its matches stay out of the
// results, and the last row says they exist and lists them.
#[test]
fn the_last_row_counts_the_matches_in_trash_and_spam_and_enter_lists_them() {
    let server = FakeImap::start(messages());
    binned(&server);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    // The quote is left open: `Enter` on the row must close it.
    t.send(Key::Char('/')).unwrap();
    t.send_str("\"dig").unwrap();
    let screen = t
        .snapshot_after(|s| list(s).contains("2 more in Trash and Spam"))
        .unwrap();
    assert!(list(&screen).contains("Weekly digest"), "{screen}");
    for out in ["Old digest", "Prize digest"] {
        assert!(!list(&screen).contains(out), "{out}: {screen}");
    }

    // The row is the last one, and no Thread: Picks stop above it, so `K`
    // after the second `J` leaves one picked, and nothing deletes it.
    t.send(Key::Enter).unwrap();
    t.send(Key::Char('J')).unwrap();
    t.wait_until(|s| hint_line(s).contains("2 picked")).unwrap();
    t.send(Key::Char('J')).unwrap();
    t.send(Key::Char('K')).unwrap();
    t.wait_until(|s| hint_line(s).contains("1 picked")).unwrap();
    escape(&mut t, |s| !hint_line(s).contains("picked"));
    t.send(Key::Char('G')).unwrap();
    // No Message is selected, so none is awaited: the Preview says what
    // the row is for.
    let screen = t
        .snapshot_after(|s| s.contains("2 more in Trash and Spam · enter lists them"))
        .unwrap();
    assert!(!screen.contains("Loading"), "{screen}");
    assert!(!screen.contains("From "), "{screen}");
    t.send(Key::Backspace).unwrap();
    t.send(Key::Enter).unwrap();
    let screen = t
        .snapshot_after(|s| list(s).contains("Old digest") && list(s).contains("Prize digest"))
        .unwrap();
    assert!(
        hint_line(&screen).contains("/\"dig\" in:trash in:spam"),
        "{screen}"
    );
    assert!(!list(&screen).contains("Weekly digest"), "{screen}");
    assert!(!list(&screen).contains("more in"), "{screen}");
    // Each card names the Folder it is in.
    for folder in ["Trash", "Spam"] {
        assert!(list(&screen).contains(folder), "{folder}: {screen}");
    }

    quit(t);
    assert_eq!(server.subjects("INBOX").len(), messages().len());
}

// The operators go one blank after the words, whether it was typed or not.
#[test]
fn enter_on_the_last_row_keeps_the_blank_the_query_ends_in() {
    let server = FakeImap::start(messages());
    binned(&server);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    t.send(Key::Char('/')).unwrap();
    t.send_str("digest ").unwrap();
    t.wait_until(|s| list(s).contains("2 more in Trash and Spam"))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.send(Key::Char('G')).unwrap();
    t.wait_until(|s| s.contains("enter lists them")).unwrap();
    t.send(Key::Enter).unwrap();
    let screen = t
        .snapshot_after(|s| list(s).contains("Old digest"))
        .unwrap();
    assert!(
        hint_line(&screen).contains("/digest in:trash in:spam"),
        "{screen}"
    );
    quit(t);
}

// Only the Folders holding a match are named.
#[test]
fn the_last_row_names_spam_alone_when_trash_holds_no_match() {
    let server = FakeImap::start(messages());
    binned(&server);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Char('/')).unwrap();
    // Of Trash and Spam, only the prize has a word starting with `p`.
    t.send_str("p").unwrap();
    let screen = t.snapshot_after(|s| list(s).contains("more in")).unwrap();
    assert!(list(&screen).contains("1 more in Spam"), "{screen}");
    assert!(!list(&screen).contains("Prize digest"), "{screen}");
    quit(t);
}

// With no other match there is nothing to crowd: Trash and Spam's are
// listed at once, each marked with its Folder.
#[test]
fn matches_only_in_trash_are_listed_at_once_and_marked() {
    let server = FakeImap::start(messages());
    binned(&server);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Char('/')).unwrap();
    // Once counted, the next Query's count takes no longer to come.
    t.send_str("digest").unwrap();
    t.wait_until(|s| list(s).contains("2 more in Trash and Spam"))
        .unwrap();
    t.send(Key::Ctrl('u')).unwrap();
    t.send_str("refund").unwrap();
    let screen = t
        .snapshot_after(|s| selected_subject(s).as_deref() == Some("Flight refund"))
        .unwrap();
    assert!(list(&screen).contains("Trash"), "{screen}");
    thread::sleep(Duration::from_secs(1));
    assert!(!list(&t.screen()).contains("more in"), "{}", t.screen());
    quit(t);
}

// The row is for what the Query leaves out: with an `in:` it leaves out
// nothing it did not ask to, and with no match there is nothing to count.
#[test]
fn a_query_with_in_or_matching_nothing_has_no_last_row() {
    let server = FakeImap::start(messages());
    binned(&server);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Char('/')).unwrap();
    t.send_str("digest").unwrap();
    t.wait_until(|s| list(s).contains("2 more in Trash and Spam"))
        .unwrap();
    t.send_str(" in:inbox").unwrap();
    let screen = t
        .snapshot_after(|s| hint_line(s).contains("in:inbox") && !list(s).contains("more in"))
        .unwrap();
    assert!(list(&screen).contains("Weekly digest"), "{screen}");

    // Nothing typed leaves nothing out; every row fits, the last too.
    t.resize(120, 50).unwrap();
    t.send(Key::Ctrl('u')).unwrap();
    t.wait_until(|s| list(s).contains("Holiday photos") && list(s).contains("Edition 1"))
        .unwrap();
    thread::sleep(Duration::from_secs(1));
    assert!(!list(&t.screen()).contains("more in"), "{}", t.screen());

    // Nothing in Trash and Spam matches, and a count of none is no row.
    t.send(Key::Ctrl('u')).unwrap();
    t.send_str("weekly").unwrap();
    t.wait_until(|s| hint_line(s).contains("/weekly") && list(s).contains("Weekly digest"))
        .unwrap();
    thread::sleep(Duration::from_millis(300));
    assert!(!list(&t.screen()).contains("more in"), "{}", t.screen());

    t.send(Key::Ctrl('u')).unwrap();
    t.send_str("zqx").unwrap();
    let screen = t.snapshot_after(|s| s.contains("no matches")).unwrap();
    assert!(!list(&screen).contains("more in"), "{screen}");
    quit(t);
}

// The count is the rows `Enter` then lists: smart case drops a match that
// differs in case, and past the newest 500 Messages it says so.
#[test]
fn the_count_is_by_smart_case_and_capped_as_the_list_is() {
    let server = FakeImap::start(messages());
    let mut binned = vec![
        message("Eve", "the weekly sum", "2023-09-01T09:00:00Z", "x"),
        message("Eve", "Weekly loss", "2023-09-02T09:00:00Z", "x"),
    ];
    binned.extend((0..501).map(|n| {
        let date = format!(
            "2023-08-{:02}T{:02}:{:02}:00Z",
            1 + n / 1440,
            n / 60 % 24,
            n % 60
        );
        message("List", "Daily digest", &date, "Today")
    }));
    server.add_folder("Trash", &["\\Trash"], binned);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Char('/')).unwrap();
    t.send_str("digest").unwrap();
    t.wait_until(|s| list(s).contains("500+ more in Trash"))
        .unwrap();
    t.send(Key::Ctrl('u')).unwrap();
    t.send_str("Weekly").unwrap();
    // Until it is counted anew, the row may still say what `digest` had.
    t.wait_until(|s| hint_line(s).contains("/Weekly") && list(s).contains(" 1 more in Trash"))
        .unwrap();
    quit(t);
}

// The Folder's name has a blank before it, however long the Snippet it cuts.
#[test]
fn a_long_snippet_stops_a_blank_before_the_folder_of_its_card() {
    let server = FakeImap::start(messages());
    let body = "x".repeat(200);
    let long = message("Eve", "Flight refund", "2023-09-01T09:00:00Z", &body);
    server.add_folder("[Gmail]/Trash", &["\\Trash"], vec![long]);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Char('/')).unwrap();
    t.send_str("refund").unwrap();
    let named = |s: &Screen| {
        let row = list(s)
            .lines()
            .find(|row| row.contains("Trash"))?
            .to_owned();
        row.contains("xxx").then_some(row)
    };
    let screen = t.snapshot_after(|s| named(s).is_some()).unwrap();
    let row = named(&screen).unwrap();
    let before = row.split("Trash").next().unwrap();
    assert!(before.ends_with(' ') && !before.ends_with("  "), "{screen}");
    quit(t);
}

/// Postal over a Cache whose forty matches of `x` in Trash take long to count,
/// beside the one of `xe`, so a Query typed next is ahead of the count of the
/// one before. No sync runs the Search anew: the server never greets.
fn slow_to_count(server: &FakeImap, home: &Home) -> Terminal {
    let mut binned: Vec<_> = (10..50)
        .map(|n| message("List", "Xylem", &format!("2023-08-02T09:{n}:00Z"), "Today"))
        .collect();
    binned.push(message("Eve", "Xenon", "2023-08-01T09:00:00Z", "Then"));
    server.add_folder("Trash", &["\\Trash"], binned);
    server.deliver(message("Eve", "Xenon", "2023-08-01T09:00:00Z", "Now"));
    let t = ready(server, home);
    let trash = "SELECT count(*) FROM message WHERE mailbox = 'Trash' AND bodied";
    let cache = || rusqlite::Connection::open(home.cache_path()).unwrap();
    wait_for(|| cache().query_row(trash, [], |row| row.get::<_, i64>(0)) == Ok(41));
    quit(t);

    let lengthen = "UPDATE message SET subject = hex(zeroblob(1000000)) || ' ' || subject
                    WHERE subject = 'Xylem'";
    assert_eq!(cache().execute(lengthen, []), Ok(40));
    server.stall(Stall::Greeting);
    let mut t = postal(home);
    t.resize(120, 40).unwrap();
    t.wait_until(|s| s.rows() == 40 && list(s).contains("Xenon"))
        .unwrap();
    t
}

// The count under way when the Query changes is of another Query.
#[test]
fn a_count_that_comes_late_is_not_shown_for_the_next_query() {
    let server = FakeImap::start(messages());
    let home = Home::for_server(&server);
    let mut t = slow_to_count(&server, &home);
    t.send(Key::Char('/')).unwrap();
    t.send_str("xe").unwrap();
    let screen = t
        .snapshot_after(|s| hint_line(s).contains("/xe") && list(s).contains("more in"))
        .unwrap();
    assert!(list(&screen).contains(" 1 more in Trash"), "{screen}");
    quit(t);
}

#[test]
fn a_count_that_comes_late_adds_no_row_to_a_cleared_query() {
    let server = FakeImap::start(messages());
    let home = Home::for_server(&server);
    let mut t = slow_to_count(&server, &home);
    t.send(Key::Char('/')).unwrap();
    t.send_str("x").unwrap();
    t.send(Key::Ctrl('u')).unwrap();
    t.wait_until(|s| list(s).contains("Quarterly report"))
        .unwrap();
    thread::sleep(Duration::from_secs(2));
    assert!(!list(&t.screen()).contains("more in"), "{}", t.screen());
    // Whatever wakes Postal next finds the count waiting.
    t.resize(120, 38).unwrap();
    let screen = t
        .snapshot_after(|s| s.rows() == 38 && hint_line(s).contains('/'))
        .unwrap();
    assert!(!list(&screen).contains("more in"), "{screen}");
    quit(t);
}
