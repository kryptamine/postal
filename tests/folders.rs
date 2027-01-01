//! Folders: `f` opens the Folder Picker over the screen, and `Enter` shows
//! the chosen Folder in the Message List.

use crate::support;

use support::{
    card::selected_subject,
    escape,
    fake_body::FakeBody,
    fake_imap::{FakeImap, FakeMessage, Refusal},
    fake_smtp::FakeSmtp,
    home::Home,
    picker::{picked, picker, reversed, show, wait_picked},
    postal, quit,
    two_accounts::{self, OTHER},
    wait_for,
};
use termlens::{Key, Screen, Terminal};

fn message(sender: &'static str, subject: &str, date: &str) -> FakeMessage {
    FakeMessage::new(sender, subject, date).body(FakeBody::plain(&format!("Body of {subject}")))
}

/// A Gmail account: the Inbox, the `[Gmail]` parent it cannot select, its
/// special-use Folders listed out of order, and labels.
fn gmail() -> FakeImap {
    let server = FakeImap::start(vec![
        message("Alice", "Inbox older", "2024-03-01T09:00:00Z"),
        message("Bob", "Inbox newest", "2024-03-02T09:00:00Z").unread(),
    ]);
    server.add_folder(
        "Work",
        &[],
        vec![
            message("Carol", "Work older", "2024-02-01T09:00:00Z").unread(),
            message("Dave", "Work newest", "2024-02-02T09:00:00Z").unread(),
        ],
    );
    server.add_folder("[Gmail]", &["\\Noselect"], vec![]);
    server.add_folder(
        "[Gmail]/Trash",
        &["\\Trash"],
        vec![message("Eve", "Thrown away", "2024-01-01T09:00:00Z")],
    );
    server.add_folder(
        "[Gmail]/Sent Mail",
        &["\\Sent"],
        vec![
            message("Me", "Sent older", "2024-01-02T09:00:00Z"),
            message("Me", "Sent newest", "2024-01-03T09:00:00Z"),
        ],
    );
    server.add_folder("Archive", &[], vec![]);
    server.add_folder("[Gmail]/Starred", &["\\Flagged"], vec![]);
    server.add_folder(
        "Work/Clients",
        &[],
        vec![message("Frank", "Client brief", "2024-02-03T09:00:00Z").unread()],
    );
    server.add_folder("[Gmail]/Spam", &["\\Junk"], vec![]);
    server.add_folder("[Gmail]/All Mail", &["\\All"], vec![]);
    server.add_folder("[Gmail]/Drafts", &["\\Drafts"], vec![]);
    server
}

fn idles(server: &FakeImap) -> usize {
    server.commands().iter().filter(|c| *c == "IDLE").count()
}

/// Started, with the Inbox shown and the sync idling.
fn ready(server: &FakeImap, home: &Home) -> Terminal {
    let mut t = postal(home);
    t.wait_until(|s| s.contains("Inbox newest")).unwrap();
    wait_for(|| idles(server) > 0);
    t
}

fn title(screen: &Screen) -> String {
    screen.row_text(0)
}

#[test]
fn the_picker_lists_special_use_folders_first_then_the_rest_with_their_counts() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    server.clear_commands();

    t.send(Key::Char('f')).unwrap();
    let screen = t
        .snapshot_after(|s| picked(s).iter().any(|row| row == "Work/Clients 1 / 1"))
        .unwrap();
    // A Folder with nothing Unread still shows it was counted.
    assert_eq!(
        picked(&screen),
        [
            "Inbox 1 / 2",
            "Starred 0",
            "Sent 2",
            "Drafts 0",
            "Local Drafts",
            "All Mail 0",
            "Spam 0",
            "Trash 1",
            "Archive 0",
            "Work 2 / 2",
            "Work/Clients 1 / 1",
        ],
        "{screen}"
    );
    // The Query stands apart from the Folders.
    let rule = &picker(&screen)[1];
    assert!(
        !rule.is_empty() && rule.chars().all(|c| c == '─'),
        "{screen}"
    );

    // IDLE gives way to the listing, and comes back after it. The shown
    // Folder's count is its own, never a `STATUS`.
    wait_for(|| idles(&server) > 0);
    let commands = server.commands();
    let at = |command: &str| commands.iter().position(|c| c.starts_with(command));
    let list = at("LIST").unwrap();
    assert!(at("DONE").unwrap() < list, "{commands:?}");
    assert!(commands[list..].iter().any(|c| c == "IDLE"), "{commands:?}");
    let statuses: Vec<_> = commands
        .iter()
        .filter(|c| c.starts_with("STATUS"))
        .collect();
    assert_eq!(statuses.len(), 9, "{commands:?}");
    assert!(
        statuses.iter().all(|c| !c.contains("INBOX")),
        "{commands:?}"
    );
    assert!(
        !statuses.iter().any(|c| c.contains("\"[Gmail]\"")),
        "{commands:?}"
    );
    assert!(title(&screen).contains(" Inbox · "), "{screen}");
    quit(t);
}

// A Folder the server will not count is only left uncounted: the rest are
// counted on the same connection.
#[test]
fn a_refused_count_leaves_that_folder_uncounted() {
    let server = gmail();
    server.refuse(Refusal::Status("Work"));
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Char('f')).unwrap();
    let screen = t
        .snapshot_after(|s| picked(s).iter().any(|row| row == "Work/Clients 1 / 1"))
        .unwrap();
    assert!(picked(&screen).iter().any(|row| row == "Work"), "{screen}");
    wait_for(|| idles(&server) > 1);
    quit(t);
    let log = std::fs::read_to_string(home.log_path()).unwrap();
    assert!(
        log.contains("counting the Messages of Work was refused"),
        "{log}"
    );
    assert!(!log.contains("retrying in"), "{log}");
}

// A long list stays in a box of bounded height on a tall terminal, and
// scrolls with the selection behind a scrollbar instead.
#[test]
fn many_folders_scroll_in_a_capped_picker() {
    let server = FakeImap::start(vec![message(
        "Alice",
        "Inbox newest",
        "2024-03-01T09:00:00Z",
    )]);
    for n in 0..40 {
        server.add_folder(&format!("Label {n:02}"), &[], vec![]);
    }

    let home = Home::for_server(&server);
    let mut t = home
        .terminal()
        .size(120, 60)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Inbox newest")).unwrap();
    t.send(Key::Char('f')).unwrap();
    let screen = t
        .snapshot_after(|s| picked(s).iter().any(|row| row.starts_with("Label 00")))
        .unwrap();
    assert!(picker(&screen).len() < 30, "{screen}");
    assert!(
        !picked(&screen).iter().any(|r| r.contains("Label 39")),
        "{screen}"
    );
    assert!(screen.contains("▐"), "{screen}");
    // The selected row takes the terminal's yellow, as in Settings.
    let inbox = (0..screen.rows())
        .find(|&r| screen.row_text(r).contains("│ Inbox "))
        .unwrap();
    let before = screen
        .row_text(inbox)
        .split("│ Inbox")
        .next()
        .unwrap()
        .chars()
        .count();
    let col = u16::try_from(before + 2).unwrap();
    let style = screen.cell(inbox, col).unwrap().style();
    assert!(
        style.reverse && style.fg == termlens::Color::Indexed(3),
        "{screen}"
    );

    for _ in 0..45 {
        t.send(Key::Down).unwrap();
    }

    let screen = t
        .snapshot_after(|s| picked(s).iter().any(|r| r.contains("Label 39")))
        .unwrap();
    assert!(
        !picked(&screen).iter().any(|r| r.starts_with("Inbox")),
        "{screen}"
    );
    quit(t);
}

#[test]
fn a_query_narrows_the_picker_and_enter_shows_the_folder_live() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Char('f')).unwrap();
    // `^u` empties the Query, or `zzwrk` would match nothing.
    t.send_str("zz").unwrap();
    t.send(Key::Ctrl('u')).unwrap();
    t.send_str("wrk").unwrap();
    let screen = t
        .snapshot_after(|s| picked(s) == ["Work 2 / 2", "Work/Clients 1 / 1"])
        .unwrap();
    assert!(picker(&screen)[0].ends_with("wrk"), "{screen}");
    assert!(screen.contains("enter open · esc close"), "{screen}");
    // `^n` and the arrows move; the selection is drawn in reverse video.
    t.send(Key::Ctrl('n')).unwrap();
    t.send(Key::Enter).unwrap();
    let screen = t
        .snapshot_after(|s| title(s).contains(" Work/Clients · "))
        .unwrap();
    assert!(picker(&screen).is_empty(), "{screen}");
    let screen = t.snapshot_after(|s| s.contains("Client brief")).unwrap();
    assert!(!screen.contains("Inbox newest"), "{screen}");
    assert_eq!(selected_subject(&screen).as_deref(), Some("Client brief"));
    t.wait_until(|s| s.contains("Body of Client brief"))
        .unwrap();
    // The Dwell marks Client brief read a second on; waited out, the
    // count below is the arrival's alone, however slow the machine.
    wait_for(|| {
        let commands = server.commands();
        commands
            .iter()
            .any(|c| c.starts_with("UID STORE 101 ") && c.contains("\\Seen"))
    });

    // IDLE now watches the Folder shown.
    wait_for(|| {
        let commands = server.commands();
        let examine = commands
            .iter()
            .position(|c| c == "EXAMINE \"Work/Clients\"");
        examine.is_some_and(|at| commands[at..].iter().any(|c| c == "IDLE"))
    });
    server.deliver_to(
        "Work/Clients",
        message("Grace", "Client reply", "2024-02-04T09:00:00Z").unread(),
    );
    let screen = t.snapshot_after(|s| s.contains("Client reply")).unwrap();
    assert!(screen.contains("Client brief"), "{screen}");
    wait_picked(&mut t, "Work/Clients 1 / 2");

    show(&mut t, "inbox");
    let screen = t.snapshot_after(|s| s.contains("Inbox newest")).unwrap();
    assert!(title(&screen).contains(" Inbox · "), "{screen}");
    assert!(!screen.contains("Client brief"), "{screen}");
    quit(t);
}

#[test]
fn from_reading_escape_comes_back_to_the_message_and_enter_goes_to_the_list() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    t.send(Key::Char('j')).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("Body of Inbox older") && !s.contains("Inbox newest"))
        .unwrap();

    t.send(Key::Char('f')).unwrap();
    t.wait_until(|s| !picker(s).is_empty()).unwrap();
    t.send(Key::Esc).unwrap();
    let screen = t.snapshot_after(|s| picker(s).is_empty()).unwrap();
    assert!(screen.contains("Body of Inbox older"), "{screen}");
    assert!(!screen.contains("Inbox newest"), "{screen}");

    show(&mut t, "sent");
    let screen = t
        .snapshot_after(|s| title(s).contains(" Sent · ") && s.contains("Sent older"))
        .unwrap();
    assert_eq!(selected_subject(&screen).as_deref(), Some("Sent newest"));
    quit(t);
}

#[test]
fn switching_ends_a_search_and_selects_the_newest_message() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    t.send(Key::Char('/')).unwrap();
    t.send_str("older").unwrap();
    t.send(Key::Enter).unwrap();
    t.snapshot_after(|s| selected_subject(s).as_deref() == Some("Inbox older"))
        .unwrap();

    show(&mut t, "work");
    let screen = t
        .snapshot_after(|s| selected_subject(s).as_deref() == Some("Work newest"))
        .unwrap();
    assert!(screen.contains("Work older"), "{screen}");
    assert!(
        !screen.row_text(screen.rows() - 1).contains("/older"),
        "{screen}"
    );

    // A Folder seen before comes back on its newest Message too.
    t.send(Key::Char('j')).unwrap();
    t.snapshot_after(|s| selected_subject(s).as_deref() == Some("Work older"))
        .unwrap();
    show(&mut t, "inbox");
    t.snapshot_after(|s| selected_subject(s).as_deref() == Some("Inbox newest"))
        .unwrap();
    show(&mut t, "work");
    t.snapshot_after(|s| selected_subject(s).as_deref() == Some("Work newest"))
        .unwrap();
    quit(t);
}

fn cached_rows(home: &Home, folder: &str) -> i64 {
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    cache
        .query_row(
            "SELECT count(*) FROM message WHERE mailbox = ?1",
            [folder],
            |row| row.get(0),
        )
        .unwrap()
}

#[test]
fn a_folder_gone_from_the_server_leaves_the_cache_and_the_inbox_shows() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    show(&mut t, "work/clients");
    t.wait_until(|s| s.contains("Client brief")).unwrap();
    wait_for(|| cached_rows(&home, "Work/Clients") == 1);

    server.remove_folder("Work/Clients");
    t.send(Key::Char('f')).unwrap();
    let screen = t
        .snapshot_after(|s| s.contains("Folder Work/Clients no longer exists"))
        .unwrap();
    let screen = if screen.contains("Inbox newest") {
        screen
    } else {
        t.snapshot_after(|s| s.contains("Inbox newest")).unwrap()
    };
    assert!(title(&screen).contains("Inbox"), "{screen}");
    t.wait_until(|s| picked(s).iter().any(|row| row == "Work 2 / 2"))
        .unwrap();
    let screen = t.snapshot_after(|s| !picked(s).is_empty()).unwrap();
    assert!(
        !picked(&screen)
            .iter()
            .any(|row| row.starts_with("Work/Clients")),
        "{screen}"
    );
    assert_eq!(cached_rows(&home, "Work/Clients"), 0);
    quit(t);
}

// After a reconnect no `LIST` comes before the resync of the shown Folder:
// that resync alone finds it gone and must drop it from the Cache.
#[test]
fn a_shown_folder_gone_while_offline_leaves_the_cache_on_the_reconnect() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    show(&mut t, "work/clients");
    t.wait_until(|s| s.contains("Client brief")).unwrap();
    wait_for(|| cached_rows(&home, "Work/Clients") == 1);

    server.fail(support::fake_imap::Outage::Offline);
    server.remove_folder("Work/Clients");
    server.recover();
    t.wait_until(|s| s.contains("Folder Work/Clients no longer exists"))
        .unwrap();
    t.wait_until(|s| s.contains("Inbox newest")).unwrap();
    assert_eq!(cached_rows(&home, "Work/Clients"), 0);
    quit(t);
}

#[test]
fn offline_the_picker_and_a_cached_folder_come_from_the_cache() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    show(&mut t, "work");
    t.wait_until(|s| s.contains("Work older")).unwrap();
    wait_for(|| cached_rows(&home, "Work") == 2);
    t.send(Key::Char('f')).unwrap();
    t.wait_until(|s| picked(s).iter().any(|row| row == "Work/Clients 1 / 1"))
        .unwrap();
    escape(&mut t, |s| picked(s).is_empty());
    quit(t);

    server.fail(support::fake_imap::Outage::Offline);
    let mut t = postal(&home);
    // Every run starts in the Inbox.
    let screen = t
        .snapshot_after(|s| s.contains("Inbox newest") && s.contains("offline"))
        .unwrap();
    assert!(title(&screen).contains(" Inbox · "), "{screen}");

    t.send(Key::Char('f')).unwrap();
    let screen = t
        .snapshot_after(|s| picked(s).iter().any(|row| row == "Work/Clients 1 / 1"))
        .unwrap();
    assert_eq!(picked(&screen).len(), 11, "{screen}");
    t.send_str("work").unwrap();
    t.wait_until(|s| picked(s).first().is_some_and(|f| f == "Work 2 / 2"))
        .unwrap();
    t.send(Key::Enter).unwrap();
    let screen = t
        .snapshot_after(|s| title(s).contains(" Work · ") && s.contains("Work older"))
        .unwrap();
    assert!(screen.contains("offline"), "{screen}");

    // A Folder never shown has no rows to show until connected.
    show(&mut t, "trash");
    let screen = t.snapshot_after(|s| title(s).contains("Trash")).unwrap();
    assert!(!screen.contains("Work older"), "{screen}");
    assert!(!screen.contains("Thrown away"), "{screen}");
    quit(t);
}

#[test]
fn a_folder_named_in_modified_utf7_shows_decoded_and_opens_by_its_server_name() {
    let server = gmail();
    server.add_folder(
        "&BBAEQARFBDgEMg-",
        &[],
        vec![message("Ivan", "Old letter", "2023-05-01T09:00:00Z")],
    );
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);

    t.send(Key::Char('f')).unwrap();
    t.send_str("архив").unwrap();
    t.wait_until(|s| picked(s).first().is_some_and(|f| f.starts_with("Архив")))
        .unwrap();
    t.send(Key::Enter).unwrap();
    let screen = t
        .snapshot_after(|s| title(s).contains("Архив") && s.contains("Old letter"))
        .unwrap();
    assert!(!screen.contains("&BBAE"), "{screen}");
    // The rows may come from the sync connection, ahead of the fetch one.
    let examined = "EXAMINE \"&BBAEQARFBDgEMg-\"";
    wait_for(|| server.commands().iter().any(|c| c == examined));
    quit(t);
}

#[test]
fn a_folder_is_found_by_a_name_with_a_backslash() {
    let server = gmail();
    server.add_folder("&BBQEPgQ8-\\&BCEEMAQ0-", &[], Vec::new());
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    t.send(Key::Char('f')).unwrap();
    t.send_str("Дом\\Сад").unwrap();
    t.wait_until(|s| {
        picker(s)
            .first()
            .is_some_and(|query| query.ends_with("Дом\\Сад"))
            && picked(s).iter().any(|f| f.starts_with("Дом\\Сад"))
    })
    .unwrap();
    quit(t);
}

/// A Folder for each case a picker row draws: a special-use one named
/// apart from its role, names whose case and byte orders differ, and one
/// too long for the box beside its counts.
fn crowded() -> (FakeImap, Home) {
    let server = FakeImap::start(vec![
        message("Alice", "Inbox newest", "2024-03-01T09:00:00Z").unread(),
    ]);
    server.add_folder(
        "Papierkorb",
        &["\\Trash"],
        vec![message("Eve", "Thrown away", "2024-01-01T09:00:00Z")],
    );
    server.add_folder("Zeta", &[], vec![]);
    server.add_folder("alpha", &[], vec![]);
    server.add_folder(
        "A folder whose name runs past the box",
        &[],
        vec![message("Carol", "Long", "2024-02-01T09:00:00Z").unread()],
    );
    let home = Home::for_server(&server);
    let config = std::fs::read_to_string(home.config_path()).unwrap();
    std::fs::write(home.config_path(), format!("icons = \"nerd\"\n{config}")).unwrap();
    (server, home)
}

fn opened(home: &Home, size: (u16, u16)) -> (Terminal, Screen) {
    let mut t = home
        .terminal()
        .size(size.0, size.1)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Inbox newest")).unwrap();
    t.send(Key::Char('f')).unwrap();
    // Each Folder's counts come on their own; Local Drafts has none.
    let counted = |row: &String| row.ends_with(|c: char| c.is_ascii_digit());
    let screen = t
        .snapshot_after(|s| {
            let rows = picked(s);
            s.contains("Trash") && rows.iter().filter(|r| !counted(r)).count() == 1
        })
        .unwrap();
    (t, screen)
}

// Every row fits: the selection spans the box, a long label is cut before
// its counts, Trash is found by its role, and names sort by letter.
#[test]
fn the_picker_draws_each_row_inside_its_box() {
    let (_server, home) = crowded();
    let (mut t, screen) = opened(&home, (50, 16));
    insta::assert_snapshot!(screen.with_styles());

    t.send_str("trash").unwrap();
    t.wait_until(|s| picked(s).len() == 1 && s.contains("Trash"))
        .unwrap();
    t.send_str("zzz").unwrap();
    t.wait_until(|s| s.contains("no matches")).unwrap();
    t.send(Key::Ctrl('u')).unwrap();
    t.wait_until(|s| picked(s).len() == 6).unwrap();
    // Four down and two back up, with `^n`, `^p` and the arrows, is Trash.
    t.send(Key::Ctrl('n')).unwrap();
    t.send(Key::Down).unwrap();
    t.send(Key::Ctrl('n')).unwrap();
    t.send(Key::Down).unwrap();
    t.send(Key::Up).unwrap();
    t.send(Key::Ctrl('p')).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("Thrown away")).unwrap();
    quit(t);
}

// More rows than fit: the selection stops short of the scrollbar, and the
// hint line drops the picker's last key rather than cut it.
#[test]
fn a_scrolled_picker_leaves_its_scrollbar_clear() {
    let (_server, home) = crowded();
    let (t, screen) = opened(&home, (30, 10));
    insta::assert_snapshot!(screen.with_styles());
    quit(t);
}

// The box keeps its Query down to three rows, and draws only its border
// below that.
#[test]
fn the_picker_draws_its_query_down_to_three_rows() {
    let (_server, home) = crowded();
    for (rows, query) in [(4, true), (3, false)] {
        let mut t = home
            .terminal()
            .size(50, rows)
            .spawn(env!("CARGO_BIN_EXE_postal"))
            .unwrap();
        t.wait_until(|s| s.contains("Folders") || s.contains("Inbox"))
            .unwrap();
        t.send(Key::Char('f')).unwrap();
        let screen = t.snapshot_after(|s| s.contains("┌ Folders")).unwrap();
        assert_eq!(screen.contains("> "), query, "{screen}");
        // The rule under the Query never takes the bottom border's row.
        assert!(screen.row_text(rows - 2).contains("└──"), "{screen}");
        quit(t);
    }
}

// Scrolled up to an Account's first Folder, the picker shows whose it is.
#[test]
fn a_scrolled_picker_keeps_the_heading_over_the_selected_folder() {
    let first = FakeImap::start(vec![message("Alice", "Alpha", "2024-03-02T09:00:00Z")]);
    let second = FakeImap::start(vec![message("Bob", "Bravo", "2024-03-01T09:00:00Z")]);
    second.as_icloud();
    for n in 0..12 {
        second.add_folder(&format!("Label {n:02}"), &[], vec![]);
    }

    let smtp = (FakeSmtp::start(), FakeSmtp::start());
    let home = two_accounts::home([&first, &second], [&smtp.0, &smtp.1], ["", ""]);
    // Listed in full once, so the next run has every row at once.
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Alpha") && s.contains("Bravo"))
        .unwrap();
    t.send(Key::Char('f')).unwrap();
    t.send_str("label").unwrap();
    t.wait_until(|s| picked(s).iter().any(|r| r.starts_with("Label 11")))
        .unwrap();
    quit(t);

    let mut t = home
        .terminal()
        .size(100, 14)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Alpha")).unwrap();
    t.send(Key::Char('f')).unwrap();
    t.wait_until(|s| reversed(s, "All Inboxes")).unwrap();
    for _ in 0..40 {
        t.send(Key::Down).unwrap();
    }

    t.wait_until(|s| reversed(s, "Local Drafts")).unwrap();
    // Its Inbox, five special-use Folders and twelve labels.
    for _ in 0..18 {
        t.send(Key::Up).unwrap();
    }

    let screen = t
        .snapshot_after(|s| picked(s).first().is_some_and(|r| r == OTHER))
        .unwrap();
    assert!(picked(&screen)[1].starts_with("Inbox"), "{screen}");
    assert!(reversed(&screen, "Inbox"), "{screen}");
    quit(t);
}
