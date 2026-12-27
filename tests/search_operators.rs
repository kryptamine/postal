//! Search by operators, `from:ada is:unread`, and the menu over the Query
//! line that completes them.

use crate::support;

use support::{
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage, INBOX},
    home::Home,
    picker::wait_picked,
    postal,
    screen::{hint_line, list},
    search::{message, messages, quit, ready, selected_subject, show, wait_selected},
    wait_for,
};
use termlens::{Key, Screen, Terminal};

/// A Search reads this many candidates at most.
const LIMIT: u32 = 500;

/// Ada's unread notes with a file, Grace's draft to Petr and Olga, and
/// Petr's invoice, newest first; each Snippet holds `engine`.
fn people() -> Vec<FakeMessage> {
    let mut ada = FakeMessage::new("Ada", "Engine notes", "2024-04-01T09:00:00Z")
        .body(FakeBody::multipart(
            "mixed",
            vec![
                FakeBody::plain("Bernoulli numbers for the engine"),
                FakeBody::file("application", "pdf").disposition_param("filename", "notes.pdf"),
            ],
        ))
        .unread();
    ada.from_address = "ada@lovelace.org";
    let mut grace = message(
        "Grace",
        "Compiler draft",
        "2024-02-01T09:00:00Z",
        "Engine of the compiler, invoice later",
    )
    .to("Petr Novak", "p.novak@example.org")
    .cc("Olga Smirnova", "olga@example.org");
    grace.from_address = "grace@navy.mil";
    let mut petr = message(
        "Petr Novak",
        "Invoice 1042",
        "2023-06-01T09:00:00Z",
        "Pay engine invoice",
    )
    .starred();
    petr.from_address = "p.novak@example.org";
    vec![ada, grace, petr]
}

const SUBJECTS: [&str; 3] = ["Engine notes", "Compiler draft", "Invoice 1042"];

/// Whether the Query is empty; how far the index is may follow it.
fn erased(screen: &Screen) -> bool {
    hint_line(screen).split_whitespace().next() == Some("/")
}

/// Types `query` into the Search under way, waits until the list holds
/// exactly the subjects `found` of `SUBJECTS`, then erases it.
fn finds(t: &mut Terminal, query: &str, found: &[&str]) {
    t.send_str(query).unwrap();
    let shown = |s: &Screen| {
        let list = list(s);
        let shown: Vec<_> = SUBJECTS.into_iter().filter(|s| list.contains(s)).collect();
        hint_line(s).contains(query) && shown == found
    };
    let none = found.is_empty();
    let screen = t
        .snapshot_after(|s| shown(s) && (!none || s.contains("no matches")))
        .unwrap_or_else(|e| panic!("{query}: {e}"));
    assert!(shown(&screen), "{query}\n{screen}");
    for _ in query.chars() {
        t.send(Key::Backspace).unwrap();
    }

    t.wait_until(erased).unwrap();
}

#[test]
fn each_operator_narrows_the_search_alone_and_with_words() {
    let server = FakeImap::start(people());
    let home = Home::for_server(&server);
    // Selected between two Queries, Ada's Message would soon be Read.
    let mut t = home
        .terminal()
        .size(120, 30)
        .env("POSTAL_DWELL", "600")
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Bernoulli")).unwrap();

    t.send(Key::Char('/')).unwrap();
    let [notes, draft, invoice] = SUBJECTS;
    for (query, found) in [
        ("from:ada", &[notes][..]),
        ("from:lovelace", &[notes]),
        // A recipient of mail someone else sent, which a bare word misses.
        ("to:novak", &[draft]),
        ("cc:smirnova", &[draft]),
        ("subject:invoice", &[invoice]),
        ("invoice", &[draft, invoice]),
        ("engine from:grace", &[draft]),
        ("is:unread", &[notes]),
        ("is:read", &[draft, invoice]),
        ("is:starred", &[invoice]),
        ("-is:starred", &[notes, draft]),
        ("has:attachment", &[notes]),
        ("before:2024-01-01", &[invoice]),
        ("after:2024-03-01", &[notes]),
        ("older:1d", &[notes, draft, invoice]),
        ("newer:7d", &[]),
        ("engine -from:ada", &[draft, invoice]),
        ("-compiler", &[notes, invoice]),
        ("-is:unread -has:attachment", &[draft, invoice]),
        ("\"engine invoice\"", &[invoice]),
        ("engine invoice", &[draft, invoice]),
        // An unknown operator is searched as words.
        ("invoice:1042", &[invoice]),
        // A known one whose value means nothing is no term at all.
        ("invoice has:pdf", &[draft, invoice]),
        ("invoice is:pinned", &[draft, invoice]),
        ("invoice in:", &[draft, invoice]),
        ("invoice -account:", &[draft, invoice]),
        ("invoice account:nobody", &[]),
    ] {
        finds(&mut t, query, found);
    }

    quit(t);
}

// A week is seven days: `newer:2w` reaches back fourteen.
#[test]
fn weeks_count_seven_days_each() {
    let ago = |days| {
        let at = chrono::Utc::now() - chrono::Duration::days(days);
        at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
    };
    let server = FakeImap::start(vec![
        message("Ada", "Ten days old", &ago(10), "Recent words"),
        message("Bob", "A month old", &ago(30), "Older words"),
    ]);
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Recent words") && s.contains("Older words"))
        .unwrap();

    t.send(Key::Char('/')).unwrap();
    for (query, found, gone) in [
        ("newer:2w", "Ten days old", "A month old"),
        ("older:2w", "A month old", "Ten days old"),
    ] {
        t.send_str(query).unwrap();
        let screen = t
            .snapshot_after(|s| hint_line(s).contains(query) && !list(s).contains(gone))
            .unwrap();
        assert!(list(&screen).contains(found), "{query}\n{screen}");
        for _ in query.chars() {
            t.send(Key::Backspace).unwrap();
        }

        t.wait_until(erased).unwrap();
    }

    quit(t);
}

#[test]
fn a_narrow_query_is_not_cut_by_the_newest_matches() {
    let mut inbox = messages();
    inbox.push(message("News", "Weekly digest", "2023-11-15T09:00:00Z", "Edition 3").unread());
    let server = FakeImap::start(inbox);
    // All newer than any Message above.
    let digests = (0..LIMIT).map(|n| {
        let date = format!(
            "2025-01-{:02}T{:02}:{:02}:00Z",
            1 + n / 1440,
            n / 60 % 24,
            n % 60
        );
        message("List", "Daily digest", &date, "Today")
    });
    server.add_folder("Lists", &[], digests.collect());
    let trashed = message("List", "Trashed digest", "2023-11-01T09:00:00Z", "Gone");
    server.add_folder("Trash", &["\\Trash"], vec![trashed]);
    let home = Home::for_server(&server);

    // Until the Folders are listed and Lists is cached whole, a Search reads
    // too few digests, and the Unread one selected as the best match is read.
    let mut t = ready(&server, &home);
    let lists = || {
        let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
        let count = "SELECT count(*) FROM message WHERE mailbox = 'Lists'";
        cache
            .query_row(count, [], |row| row.get::<_, u32>(0))
            .unwrap_or(0)
    };
    wait_for(|| lists() == LIMIT);
    wait_for(|| {
        std::fs::read_to_string(home.log_path()).is_ok_and(|log| log.contains("listed 3 Folders"))
    });

    t.send(Key::Char('/')).unwrap();
    t.send_str("digest").unwrap();
    t.wait_until(|s| hint_line(s).contains("type more"))
        .unwrap();
    for _ in 0.."digest".len() {
        t.send(Key::Backspace).unwrap();
    }

    for (query, shown) in [
        ("digest is:unread", "Edition 3"),
        ("digest before:2024-01-01", "Edition 2"),
        ("digest in:trash", "Trashed digest"),
    ] {
        t.send_str(query).unwrap();
        let screen = t
            .snapshot_after(|s| hint_line(s).contains(query) && list(s).contains(shown))
            .unwrap();
        assert!(!list(&screen).contains("Daily digest"), "{screen}");
        assert!(!hint_line(&screen).contains("type more"), "{screen}");
        for _ in query.chars() {
            t.send(Key::Backspace).unwrap();
        }

        t.wait_until(erased).unwrap();
    }

    quit(t);
}

fn ends(screen: &Screen, end: &str) -> bool {
    hint_line(screen).trim_end().ends_with(end)
}

#[test]
fn the_menu_suggests_what_the_last_word_can_become() {
    let server = FakeImap::start(people());
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Bernoulli")).unwrap();

    // Every operator for an empty Query.
    t.send(Key::Char('/')).unwrap();
    let screen = t
        .snapshot_after(|s| s.contains("by name or address"))
        .unwrap();
    for operator in [
        "from:", "subject:", "is:", "has:", "in:", "account:", "newer:",
    ] {
        assert!(screen.contains(operator), "{operator}\n{screen}");
    }

    t.send_str("fr").unwrap();
    // The one suggestion left still has its menu.
    t.wait_until(|s| {
        hint_line(s).contains("/fr") && !s.contains("subject:") && s.contains("by name or address")
    })
    .unwrap();
    t.send(Key::Tab).unwrap();
    t.wait_until(|s| hint_line(s).contains("/from:")).unwrap();

    // Correspondents by a word of their name.
    t.send_str("ada").unwrap();
    t.wait_until(|s| s.contains("ada@lovelace.org")).unwrap();
    t.send(Key::Tab).unwrap();
    let screen = t
        .snapshot_after(|s| hint_line(s).contains("/from:ada@lovelace.org"))
        .unwrap();
    assert_eq!(selected_subject(&screen).as_deref(), Some("Engine notes"));

    // Tab and Shift-Tab go round the suggestions.
    t.send_str(" is:").unwrap();
    t.wait_until(|s| s.contains("not yet read")).unwrap();
    t.send(Key::Tab).unwrap();
    t.wait_until(|s| ends(s, "is:unread")).unwrap();
    t.send(Key::Tab).unwrap();
    t.wait_until(|s| ends(s, "is:read")).unwrap();
    t.send(Key::BackTab).unwrap();
    t.wait_until(|s| ends(s, "is:unread")).unwrap();
    quit(t);
}

// The menu's left edge is by the word it completes; longer than its box, it
// shows the selection and a scrollbar; with no room for one row, no menu.
#[test]
fn the_menu_sits_by_its_word_and_scrolls_to_the_selection() {
    let server = FakeImap::start(people());
    let home = Home::for_server(&server);
    let mut t = home
        .terminal()
        .size(90, 6)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Ada")).unwrap();
    t.send(Key::Char('/')).unwrap();
    t.send_str("engine from:").unwrap();
    t.wait_until(|s| s.contains("ada@lovelace.org")).unwrap();
    // Shift-Tab first takes the last suggestion.
    t.send(Key::BackTab).unwrap();
    let screen = t.snapshot_after(|s| ends(s, "olga@example.org")).unwrap();
    insta::assert_snapshot!(screen.with_styles());

    t.resize(90, 3).unwrap();
    let screen = t
        .snapshot_after(|s| s.rows() == 3 && ends(s, "olga@example.org"))
        .unwrap();
    insta::assert_snapshot!("the_menu_without_room", screen.with_styles());
    quit(t);
}

#[test]
fn the_menu_finds_people_by_a_word_of_their_name_and_lists_every_folder() {
    let server = FakeImap::start(people());
    server.add_folder(
        "Project X",
        &[],
        vec![message(
            "Linus",
            "Kernel plan",
            "2024-05-01T09:00:00Z",
            "Merge window",
        )],
    );
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Bernoulli")).unwrap();
    show(&mut t, "proj", " Project X · ", "Kernel plan");
    show(&mut t, "inbox", " Inbox · ", "Engine notes");

    t.send(Key::Char('/')).unwrap();
    t.send_str("from:smir").unwrap();
    t.wait_until(|s| ends(s, "from:smir") && s.contains("│ olga@example.org"))
        .unwrap();
    for _ in 0.."smir".len() {
        t.send(Key::Backspace).unwrap();
    }

    t.send_str(" in:").unwrap();
    t.wait_until(|s| ends(s, "in:") && s.contains("│ Inbox ") && s.contains("│ Project X"))
        .unwrap();
    quit(t);
}

// The narrowest menu there is: one letter in a box, typed in the other case.
#[test]
fn a_folder_of_one_letter_is_suggested() {
    let server = FakeImap::start(people());
    // `Я` in modified UTF-7.
    server.add_folder("&BC8-", &[], Vec::new());
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Bernoulli")).unwrap();
    wait_picked(&mut t, "Я 0");
    t.send(Key::Char('/')).unwrap();
    t.send_str("in:я").unwrap();
    t.wait_until(|s| ends(s, "in:я") && s.contains("│ Я │"))
        .unwrap();
    quit(t);
}

#[test]
fn a_folder_with_a_space_is_written_quoted() {
    let server = FakeImap::start(people());
    server.add_folder(
        "Project X",
        &[],
        vec![message(
            "Linus",
            "Kernel plan",
            "2024-05-01T09:00:00Z",
            "Merge window",
        )],
    );
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Bernoulli")).unwrap();
    show(&mut t, "proj", " Project X · ", "Kernel plan");
    show(&mut t, "inbox", " Inbox · ", "Engine notes");

    t.send(Key::Char('/')).unwrap();
    t.send_str("in:proj").unwrap();
    t.wait_until(|s| s.contains("Project X")).unwrap();
    t.send(Key::Tab).unwrap();
    let screen = t
        .snapshot_after(|s| {
            hint_line(s).contains("/in:\"Project X\"") && list(s).contains("Kernel plan")
        })
        .unwrap();
    assert!(!list(&screen).contains("Engine notes"), "{screen}");

    // A space inside an open quote is still the word.
    for _ in 0.."in:\"Project X\"".len() {
        t.send(Key::Backspace).unwrap();
    }

    t.send_str("in:\"project ").unwrap();
    t.wait_until(|s| hint_line(s).contains("/in:\"project") && s.contains("Project X"))
        .unwrap();
    quit(t);
}

#[test]
fn escape_closes_the_menu_before_it_ends_the_search() {
    let server = FakeImap::start(people());
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Bernoulli")).unwrap();

    t.send(Key::Char('/')).unwrap();
    t.send_str("i").unwrap();
    t.wait_until(|s| s.contains("read or starred")).unwrap();
    t.send(Key::Esc).unwrap();
    let screen = t
        .snapshot_after(|s| !s.contains("read or starred"))
        .unwrap();
    assert!(hint_line(&screen).contains("/i"), "{screen}");

    // Still typing: the next key goes into the Query.
    t.send_str("nvoice").unwrap();
    t.wait_until(|s| hint_line(s).contains("/invoice")).unwrap();
    t.send(Key::Esc).unwrap();
    let screen = t
        .snapshot_after(|s| !hint_line(s).contains("/invoice"))
        .unwrap();
    assert!(list(&screen).contains("Engine notes"), "{screen}");
    quit(t);
}

#[test]
fn a_message_read_while_the_search_is_open_stays_in_it() {
    let server = FakeImap::start(people());
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Bernoulli")).unwrap();

    // Selected, the match is marked read after a Dwell: dropping it would
    // select the next Unread, and so read them all.
    t.send(Key::Char('/')).unwrap();
    t.send_str("is:unread").unwrap();
    wait_selected(&mut t, "Engine notes");
    wait_for(|| server.seen(INBOX, FIRST_UID));

    // Shown read, or gone.
    let unread = |s: &Screen| {
        let row = (0..s.rows()).find(|&row| s.row_text(row).contains("Ada"));
        row.and_then(|row| s.cell(row, 2))
            .map(|cell| cell.contents() == "●")
    };
    let screen = t.snapshot_after(|s| unread(s) != Some(true)).unwrap();
    assert!(list(&screen).contains("Engine notes"), "{screen}");
    assert!(!list(&screen).contains("Compiler draft"), "{screen}");
    quit(t);
}

#[test]
fn tab_enters_the_menu_where_j_and_k_go_round_it() {
    let server = FakeImap::start(people());
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Bernoulli")).unwrap();

    // Straight from `/`: the menu of every operator.
    t.send(Key::Char('/')).unwrap();
    t.wait_until(|s| s.contains("by name or address")).unwrap();
    t.send(Key::Tab).unwrap();
    t.wait_until(|s| ends(s, "/from:")).unwrap();
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| ends(s, "/to:")).unwrap();
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| ends(s, "/cc:")).unwrap();
    t.send(Key::Char('k')).unwrap();
    t.send(Key::Char('k')).unwrap();
    t.wait_until(|s| ends(s, "/from:")).unwrap();

    // Enter takes it, and the menu suggests for it.
    t.send(Key::Enter).unwrap();
    let screen = t
        .snapshot_after(|s| s.contains("ada@lovelace.org"))
        .unwrap();
    assert!(ends(&screen, "/from:"), "{screen}");

    // Out of the menu, `j` is typed.
    t.send_str("j").unwrap();
    t.wait_until(|s| ends(s, "/from:j")).unwrap();
    quit(t);
}

// The operators of a typed Query stand out from its words, and the cursor
// waits after it; a hint line with no room for either shows no cursor.
#[test]
fn the_query_line_marks_its_operators_and_holds_the_cursor() {
    let server = FakeImap::start(people());
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Engine notes")).unwrap();
    t.send(Key::Char('/')).unwrap();
    t.send_str("from:ada engine").unwrap();
    let screen = t
        .snapshot_after(|s| {
            hint_line(s).contains("/from:ada engine") && list(s).contains("Engine notes")
        })
        .unwrap();
    let row = screen.rows() - 1;
    let line = hint_line(&screen);
    let start = u16::try_from(line.find("from:").unwrap()).unwrap();
    let marked: String = line
        .chars()
        .zip(0..)
        .filter(|&(_, col)| screen.cell(row, col).unwrap().style().bold)
        .map(|(c, _)| c)
        .collect();
    assert_eq!(marked, "/from:", "{line}");
    let end = start + u16::try_from("from:ada engine".len()).unwrap();
    assert_eq!(screen.cursor(), (row, end, true), "{screen}");
    quit(t);

    let mut t = home
        .terminal()
        .size(3, 10)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.row_text(s.rows() - 1).contains('?'))
        .unwrap();
    t.send(Key::Char('/')).unwrap();
    let screen = t
        .snapshot_after(|s| s.row_text(s.rows() - 1).contains('/'))
        .unwrap();
    assert!(!screen.cursor().2, "{screen}");
    quit(t);

    // A Query wider than its line shows its end, a column left for the cursor.
    let mut t = home
        .terminal()
        .size(20, 10)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Ada")).unwrap();
    t.send(Key::Char('/')).unwrap();
    t.send_str("abcdefghijklmnopqrstuvwxyz").unwrap();
    let screen = t.snapshot_after(|s| hint_line(s).contains('z')).unwrap();
    assert_eq!(
        hint_line(&screen).trim_end(),
        " /klmnopqrstuvwxyz",
        "{screen}"
    );
    quit(t);
}
