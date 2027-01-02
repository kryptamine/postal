//! Labels put on Messages and taken off with `t`, through the fake server's
//! `X-GM-LABELS`, and their Undo with `u`. See ADR 0049.

use crate::support;

use support::{
    escape,
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage, INBOX, Outage, Refusal, Stall},
    home::Home,
    log_says,
    picker::{label_rows, labeller, move_rows, show_until},
    quit,
    screen::hint_line,
    wait_for,
};
use termlens::{Key, Screen, Terminal};

const ALL_MAIL: &str = "[Gmail]/All Mail";
const TRASH: &str = "[Gmail]/Trash";
const HALDEN: &str = "Payments/Halden Hosting";

fn message(sender: &'static str, subject: &str, day: u32) -> FakeMessage {
    FakeMessage::new(sender, subject, &format!("2024-03-{day:02}T09:00:00Z"))
        .body(FakeBody::plain(&format!("Body of {subject}")))
}

/// Gmail with an Inbox of three Threads, newest first: Carol's, Bob's and
/// Alice's, and the Labels `Bills`, `Payments/Halden Hosting` and `Trips`.
fn gmail() -> FakeImap {
    with(vec![
        message("Alice", "Oldest", 1),
        message("Bob", "Middle", 2),
        message("Carol", "Newest", 3),
    ])
}

fn with(messages: Vec<FakeMessage>) -> FakeImap {
    let server = FakeImap::start(messages);
    for label in ["Trips", "Bills", HALDEN] {
        server.add_folder(label, &[], Vec::new());
    }

    server.add_folder("[Gmail]/Important", &["\\Important"], Vec::new());
    server.add_folder(TRASH, &["\\Trash"], Vec::new());
    server.add_all_mail(ALL_MAIL);
    server
}

/// Wide enough for two Labels beside a Snippet; asks for changed Labels
/// every second.
fn postal(home: &Home) -> Terminal {
    home.terminal()
        .size(140, 30)
        .env("POSTAL_LABEL_POLL", "1")
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

/// Started on the newest Message's Preview, with the Folders listed, All Mail
/// cached and the sync idling.
fn ready(server: &FakeImap, home: &Home, newest: &str) -> Terminal {
    let mut t = postal(home);
    t.wait_until(|s| s.contains(&format!("Body of {newest}")))
        .unwrap();
    wait_for(|| log_says(home, "read the Labels of every Message"));
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    t
}

fn open(t: &mut Terminal) -> Screen {
    t.send(Key::Char('t')).unwrap();
    t.snapshot_after(|s| !label_rows(s).is_empty()).unwrap()
}

/// Types `query` into the popup, until its first row reads `first`.
fn find(t: &mut Terminal, query: &str, first: &str) {
    t.send_str(query).unwrap();
    t.wait_until(|s| label_rows(s).first().is_some_and(|row| row == first))
        .unwrap();
}

/// Puts the Label `query` finds, or takes it off, as its `row` says.
fn tick(t: &mut Terminal, query: &str, row: &str) {
    open(t);
    find(t, query, row);
    t.send(Key::Tab).unwrap();
    t.wait_until(|s| label_rows(s).iter().all(|shown| shown != row))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| labeller(s).is_empty()).unwrap();
}

/// The Message List, whose cards end with their Labels.
fn cards(screen: &Screen) -> Vec<String> {
    let rows = (0..screen.rows()).map(|row| screen.row_text(row));
    rows.filter_map(|row| Some(row.strip_prefix('│')?.split_once('│')?.0.to_owned()))
        .collect()
}

fn labelled(screen: &Screen, sender: &str, shown: &str) -> bool {
    let cards = cards(screen);
    let first = cards.iter().position(|row| row.contains(sender));
    let last = first.and_then(|row| cards.get(row + 2));
    last.is_some_and(|row| row.trim_end().ends_with(shown))
}

fn listed(screen: &Screen, text: &str) -> bool {
    cards(screen).iter().any(|row| row.contains(text))
}

fn stores(server: &FakeImap) -> Vec<String> {
    let commands = server.commands().into_iter();
    commands.filter(|c| c.contains("X-GM-LABELS (\"")).collect()
}

#[test]
fn enter_puts_the_label_found_on_and_the_message_stays() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");

    let screen = open(&mut t);
    assert_eq!(
        label_rows(&screen),
        ["[ ] Bills", "[ ] Payments/Halden Hosting", "[ ] Trips"],
        "{screen}"
    );
    // `Space` is typed, for a name of two words.
    find(&mut t, "halden host", "[ ] Payments/Halden Hosting");
    t.send(Key::Enter).unwrap();
    let screen = t
        .snapshot_after(|s| labeller(s).is_empty() && labelled(s, "Carol", " Halden Hosting"))
        .unwrap();
    assert!(
        hint_line(&screen).contains("labeled Payments/Halden Hosting · u to undo"),
        "{screen}"
    );
    wait_for(|| server.subjects(HALDEN) == ["Newest"]);
    quit(t);
    assert_eq!(server.subjects(INBOX), ["Oldest", "Middle", "Newest"]);
    assert_eq!(
        stores(&server),
        [format!(
            "UID STORE {} +X-GM-LABELS (\"{HALDEN}\")",
            FIRST_UID + 2
        )]
    );
}

// A Label the Message has already is not stored again, and nothing says so.
#[test]
fn enter_on_a_label_already_on_only_closes_the_popup() {
    let server = gmail();
    server.label(FIRST_UID + 2, "Trips");
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");

    // Those on the Messages come first.
    let screen = open(&mut t);
    assert_eq!(
        label_rows(&screen),
        ["[x] Trips", "[ ] Bills", "[ ] Payments/Halden Hosting"],
        "{screen}"
    );
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| labeller(s).is_empty()).unwrap();
    let screen = t
        .snapshot_after(|s| labelled(s, "Carol", " Trips"))
        .unwrap();
    assert!(!hint_line(&screen).contains("undo"), "{screen}");

    // Nor does `Esc` apply a tick.
    open(&mut t);
    t.send(Key::Tab).unwrap();
    t.wait_until(|s| label_rows(s).contains(&"[ ] Trips".to_owned()))
        .unwrap();
    escape(&mut t, |s| labeller(s).is_empty());
    t.wait_until(|s| labelled(s, "Carol", " Trips")).unwrap();
    quit(t);
    assert_eq!(stores(&server), Vec::<String>::new());
}

#[test]
fn ticks_put_labels_on_and_take_them_off_in_one_undo() {
    let server = gmail();
    server.label(FIRST_UID + 2, "Trips");
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");

    open(&mut t);
    t.send(Key::Tab).unwrap();
    t.wait_until(|s| label_rows(s).contains(&"[ ] Trips".to_owned()))
        .unwrap();
    // A tick clears the Query for the next name.
    find(&mut t, "bil", "[ ] Bills");
    t.send(Key::Tab).unwrap();
    t.wait_until(|s| label_rows(s) == ["[ ] Trips", "[x] Bills", "[ ] Payments/Halden Hosting"])
        .unwrap();
    t.send(Key::Enter).unwrap();
    let screen = t
        .snapshot_after(|s| labelled(s, "Carol", " Bills"))
        .unwrap();
    assert!(
        hint_line(&screen).contains("Labels changed · u to undo"),
        "{screen}"
    );
    assert!(!listed(&screen, "Trips"), "{screen}");
    wait_for(|| server.subjects("Bills") == ["Newest"] && server.subjects("Trips").is_empty());

    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| labelled(s, "Carol", " Trips") && !listed(s, "Bills"))
        .unwrap();
    wait_for(|| server.subjects("Trips") == ["Newest"] && server.subjects("Bills").is_empty());
    quit(t);
}

#[test]
fn an_undo_before_the_server_has_the_change_leaves_it_as_it_was() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    server.stall(Stall::Store);
    tick(&mut t, "bil", "[ ] Bills");
    t.wait_until(|s| labelled(s, "Carol", " Bills")).unwrap();
    wait_for(|| stores(&server).len() == 1);

    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| !listed(s, "Bills")).unwrap();
    server.release();
    wait_for(|| stores(&server).len() == 2);
    wait_for(|| server.subjects("Bills").is_empty());
    t.wait_until(|s| !listed(s, "Bills")).unwrap();
    quit(t);
    assert!(stores(&server)[1].contains("-X-GM-LABELS"));
}

#[test]
fn a_mixed_tick_left_alone_changes_nothing() {
    let server = gmail();
    server.label(FIRST_UID + 1, "Trips");
    server.label(FIRST_UID + 2, "Bills");
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    t.send(Key::Char('J')).unwrap();

    let screen = open(&mut t);
    assert_eq!(
        label_rows(&screen),
        ["[-] Bills", "[-] Trips", "[ ] Payments/Halden Hosting"],
        "{screen}"
    );
    t.send(Key::Tab).unwrap();
    t.wait_until(|s| label_rows(s)[0] == "[x] Bills").unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| labelled(s, "Bob", " Bills   Trips") && labelled(s, "Carol", " Bills"))
        .unwrap();
    wait_for(|| server.subjects("Bills").len() == 2);
    quit(t);
    // Carol's had it already.
    assert_eq!(
        stores(&server),
        [format!(
            "UID STORE {} +X-GM-LABELS (\"Bills\")",
            FIRST_UID + 1
        )]
    );
    assert_eq!(server.subjects("Trips"), ["Middle"]);
}

// Each Message is found in All Mail by its Gmail ID, and a pile of Picks
// by a few searches rather than one each.
#[test]
fn many_picks_are_found_by_few_searches() {
    let server = with(
        (1..=60)
            .map(|n| message("Ada", &format!("Note {n:02}"), 1))
            .collect(),
    );
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Note 60");
    server.clear_commands();
    t.send_str(&"J".repeat(59)).unwrap();
    t.wait_until(|s| hint_line(s).contains("60 picked"))
        .unwrap();
    tick(&mut t, "bil", "[ ] Bills");
    wait_for(|| server.subjects("Bills").len() == 60);
    quit(t);
    let commands = server.commands().into_iter();
    let searches = commands.filter(|c| c.starts_with("UID SEARCH") && c.contains("X-GM-MSGID"));
    assert_eq!(searches.count(), 2);
}

/// Shows `Bills`, of Carol's and Bob's Messages.
fn in_bills(server: &FakeImap, home: &Home) -> Terminal {
    server.label(FIRST_UID + 1, "Bills");
    server.label(FIRST_UID + 2, "Bills");
    let mut t = ready(server, home, "Newest");
    show_until(&mut t, "bills", " Bills · ", "Body of Newest");
    t
}

#[test]
fn taking_off_the_shown_label_takes_the_message_out_and_undo_brings_it_back() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = in_bills(&server, &home);
    tick(&mut t, "bil", "[x] Bills");
    let screen = t
        .snapshot_after(|s| !listed(s, "Newest") && s.contains("Body of Middle"))
        .unwrap();
    assert!(
        hint_line(&screen).contains("took off Bills · u to undo"),
        "{screen}"
    );
    wait_for(|| server.subjects("Bills") == ["Middle"]);
    assert_eq!(server.subjects(ALL_MAIL).len(), 3);
    assert_eq!(server.subjects(INBOX).len(), 3);

    // Gmail gives it another UID there, so for a moment it has two rows.
    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| listed(s, "Newest") && s.contains("Body of Newest"))
        .unwrap();
    wait_for(|| server.subjects("Bills") == ["Middle", "Newest"]);
    wait_for(|| cached(&home, "SELECT count(*) FROM moved") == 0);
    let screen = t.snapshot_after(|s| listed(s, "Newest")).unwrap();
    quit(t);
    assert_eq!(
        cards(&screen)
            .iter()
            .filter(|row| row.contains("Body of Newest"))
            .count(),
        1,
        "{screen}"
    );
    let held = "SELECT count(*) FROM message WHERE mailbox = 'Bills'";
    assert_eq!(cached(&home, held), 2);
}

// The resync finds the Folder empty after the Undo put the row back, and
// before the server has the Label on again.
#[test]
fn the_only_message_of_a_label_stays_once_undo_brings_it_back() {
    let server = gmail();
    server.label(FIRST_UID + 2, "Bills");
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    server.clear_commands();
    show_until(&mut t, "bills", " Bills · ", "Body of Newest");
    // The resync that opening it makes is to be over: the stall is for the next.
    wait_for(|| {
        let commands = server.commands();
        let counted = commands.iter().position(|c| c == "UID SEARCH UNSEEN");
        counted.is_some_and(|at| commands[at..].iter().any(|c| c == "IDLE"))
    });
    server.stall(Stall::Unseen);
    server.clear_commands();
    tick(&mut t, "bil", "[x] Bills");
    t.wait_until(|s| !listed(s, "Newest")).unwrap();
    wait_for(|| server.subjects("Bills").is_empty());
    wait_for(|| server.commands().iter().any(|c| c == "UID SEARCH UNSEEN"));
    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| listed(s, "Newest")).unwrap();

    server.stall(Stall::Store);
    wait_for(|| stores(&server).len() == 2);
    let held = "SELECT count(*) FROM message WHERE mailbox = 'Bills'";
    assert_eq!(cached(&home, held), 1);

    server.release();
    wait_for(|| server.subjects("Bills") == ["Newest"]);
    wait_for(|| cached(&home, "SELECT count(*) FROM moved") == 0);
    assert_eq!(cached(&home, held), 1);
    quit(t);
}

// As above, with another Message come to the Folder meanwhile.
#[test]
fn a_message_of_a_label_stays_once_undo_brings_it_back_among_others() {
    let server = gmail();
    server.label(FIRST_UID + 2, "Bills");
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    server.clear_commands();
    show_until(&mut t, "bills", " Bills · ", "Body of Newest");
    // The resync that opening it makes is to be over: the stall is for the next.
    wait_for(|| {
        let commands = server.commands();
        let counted = commands.iter().position(|c| c == "UID SEARCH UNSEEN");
        counted.is_some_and(|at| commands[at..].iter().any(|c| c == "IDLE"))
    });
    server.stall(Stall::Store);
    server.clear_commands();
    tick(&mut t, "bil", "[x] Bills");
    t.wait_until(|s| !listed(s, "Newest")).unwrap();
    wait_for(|| stores(&server).len() == 1);
    server.label(FIRST_UID, "Bills");
    server.stall(Stall::Unseen);
    wait_for(|| server.subjects("Bills") == ["Oldest"]);
    wait_for(|| server.commands().iter().any(|c| c == "UID SEARCH UNSEEN"));
    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| listed(s, "Newest")).unwrap();

    server.stall(Stall::Store);
    wait_for(|| stores(&server).len() == 2);
    let held = "SELECT count(*) FROM message WHERE mailbox = 'Bills'";
    assert_eq!(cached(&home, held), 2);
    server.release();
    quit(t);
}

#[test]
fn the_shown_label_taken_off_is_back_by_undo_before_the_server_has_it() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = in_bills(&server, &home);
    server.stall(Stall::Store);
    tick(&mut t, "bil", "[x] Bills");
    t.wait_until(|s| !listed(s, "Newest")).unwrap();
    wait_for(|| stores(&server).len() == 1);
    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| listed(s, "Newest") && s.contains("Body of Newest"))
        .unwrap();

    server.release();
    wait_for(|| stores(&server).len() == 2);
    wait_for(|| server.subjects("Bills").len() == 2);
    wait_for(|| cached(&home, "SELECT count(*) FROM moved") == 0);
    let screen = t.snapshot_after(|s| listed(s, "Newest")).unwrap();
    quit(t);
    assert_eq!(
        cards(&screen)
            .iter()
            .filter(|row| row.contains("Body of Newest"))
            .count(),
        1,
        "{screen}"
    );
}

fn cached(home: &Home, sql: &str) -> i64 {
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    cache.query_row(sql, [], |row| row.get(0)).unwrap()
}

#[test]
fn a_change_made_offline_shows_and_reaches_the_server_on_the_next_run() {
    let server = gmail();
    server.label(FIRST_UID + 2, "Trips");
    let home = Home::for_server(&server);
    quit(ready(&server, &home, "Newest"));
    server.fail(Outage::Offline);

    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();
    tick(&mut t, "bil", "[ ] Bills");
    t.wait_until(|s| labelled(s, "Carol", " Bills   Trips"))
        .unwrap();
    tick(&mut t, "tri", "[x] Trips");
    t.wait_until(|s| labelled(s, "Carol", " Bills")).unwrap();
    quit(t);

    let mut t = postal(&home);
    t.wait_until(|s| labelled(s, "Carol", " Bills")).unwrap();
    server.recover();
    wait_for(|| server.subjects("Bills") == ["Newest"] && server.subjects("Trips").is_empty());
    quit(t);
}

// All Mail has the Message only once it is back out of Trash.
#[test]
fn a_label_put_on_a_message_on_its_way_out_of_trash_arrives() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| !listed(s, "Newest")).unwrap();
    wait_for(|| server.subjects(TRASH) == ["Newest"]);
    wait_for(|| {
        cached(
            &home,
            "SELECT count(*) FROM moved WHERE want_away != at_away",
        ) == 0
    });

    server.fail(Outage::Offline);
    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| s.contains("Body of Newest") && listed(s, "Newest"))
        .unwrap();
    tick(&mut t, "bil", "[ ] Bills");
    server.recover();
    wait_for(|| server.subjects(INBOX).len() == 3);
    wait_for(|| cached(&home, "SELECT count(*) FROM label_change") == 0);
    assert_eq!(server.subjects("Bills"), ["Newest"]);
    t.wait_until(|s| labelled(s, "Carol", " Bills")).unwrap();
    quit(t);
}

// A Delete takes the Message from All Mail, where its Labels are stored.
#[test]
fn a_label_put_on_before_a_delete_is_not_refused() {
    let server = gmail();
    let home = Home::for_server(&server);
    quit(ready(&server, &home, "Newest"));
    server.fail(Outage::Offline);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();
    tick(&mut t, "bil", "[ ] Bills");
    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| !listed(s, "Newest")).unwrap();
    server.recover();
    wait_for(|| server.subjects(TRASH) == ["Newest"]);
    quit(t);
    assert_eq!(stores(&server).len(), 1);
}

// The Label off first would take the Message from under the Move.
#[test]
fn a_move_out_of_a_label_then_taken_off_still_arrives() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = in_bills(&server, &home);
    server.fail(Outage::Offline);
    t.send(Key::Char('m')).unwrap();
    t.wait_until(|s| !move_rows(s).is_empty()).unwrap();
    t.send_str("trips").unwrap();
    t.wait_until(|s| {
        move_rows(s)
            .first()
            .is_some_and(|row| row.starts_with("Trips"))
    })
    .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| !listed(s, "Newest")).unwrap();
    show_until(&mut t, "inbox", " Inbox · ", "Body of Newest");
    tick(&mut t, "bil", "[x] Bills");

    server.recover();
    wait_for(|| cached(&home, "SELECT count(*) FROM label_change") == 0);
    wait_for(|| server.subjects("Trips") == ["Newest"]);
    quit(t);
    assert_eq!(server.subjects("Bills"), ["Middle"]);
}

// The sync is told of `Trips` while the server still has `Bills` on.
#[test]
fn a_sync_of_labels_keeps_a_change_still_queued() {
    let server = gmail();
    server.label(FIRST_UID + 2, "Bills");
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    server.stall(Stall::Store);
    tick(&mut t, "bil", "[x] Bills");
    wait_for(|| stores(&server).len() == 1);

    server.label(FIRST_UID + 2, "Trips");
    let screen = t
        .snapshot_after(|s| listed(s, "Trips") && labelled(s, "Carol", " Trips"))
        .unwrap();
    assert!(!listed(&screen, "Bills"), "{screen}");
    assert_eq!(server.subjects("Bills"), ["Newest"]);
    server.release();
    wait_for(|| server.subjects("Bills").is_empty());
    quit(t);
}

#[test]
fn a_refused_change_is_dropped_for_what_the_server_has() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = in_bills(&server, &home);
    server.refuse(Refusal::Store);
    tick(&mut t, "bil", "[x] Bills");
    wait_for(|| stores(&server).len() == 1);
    t.wait_until(|s| listed(s, "Newest") && labelled(s, "Carol", "Body of Newest"))
        .unwrap();
    wait_for(|| cached(&home, "SELECT count(*) FROM label_change") == 0);

    tick(&mut t, "tri", "[ ] Trips");
    wait_for(|| stores(&server).len() == 2);
    let screen = t.snapshot_after(|s| !listed(s, "Trips")).unwrap();
    // Gmail has the Label: only the change was refused.
    assert!(!hint_line(&screen).contains("refused"), "{screen}");
    assert_eq!(
        cached(&home, "SELECT count(*) FROM label WHERE name = 'Trips'"),
        0
    );
    assert_eq!(cached(&home, "SELECT count(*) FROM moved"), 0);

    // Nothing of it is left to send.
    server.accept();
    server.deliver_to("Bills", message("Dave", "Later", 4));
    wait_for(|| {
        cached(
            &home,
            "SELECT count(*) FROM message WHERE subject = 'Later'",
        ) > 0
    });
    quit(t);
    assert_eq!(stores(&server).len(), 2);
}

#[test]
fn in_reading_the_message_at_the_cursor_is_labelled_alone() {
    let server = with(vec![
        message("Alice", "Plan", 1).in_thread(1),
        message("Bob", "Plan again", 2).in_thread(1),
    ]);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Plan again");
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| hint_line(s).contains("q back")).unwrap();
    tick(&mut t, "tri", "[ ] Trips");
    wait_for(|| server.subjects("Trips") == ["Plan again"]);
    t.send(Key::Char('q')).unwrap();
    t.wait_until(|s| s.contains(" Inbox · ")).unwrap();

    // In the Message List the whole Thread is.
    let screen = open(&mut t);
    assert_eq!(label_rows(&screen)[0], "[-] Trips", "{screen}");
    escape(&mut t, |s| labeller(s).is_empty());
    tick(&mut t, "bil", "[ ] Bills");
    wait_for(|| server.subjects("Bills") == ["Plan", "Plan again"]);
    quit(t);
}

#[test]
fn a_thread_found_by_a_search_is_labelled() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    t.send(Key::Char('/')).unwrap();
    t.send_str("Middle").unwrap();
    t.wait_until(|s| s.contains("Body of Middle") && !listed(s, "Newest"))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| hint_line(s).contains("help")).unwrap();
    tick(&mut t, "bil", "[ ] Bills");
    t.wait_until(|s| labelled(s, "Bob", " Bills")).unwrap();
    wait_for(|| server.subjects("Bills") == ["Middle"]);
    quit(t);
}

#[test]
fn a_click_ticks_the_label_it_lands_on() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    let screen = open(&mut t);
    let row = (0..screen.rows())
        .find(|&row| screen.row_text(row).contains("[ ] ● Trips"))
        .unwrap();
    let text = screen.row_text(row);
    let before = text.split("Trips").next().unwrap().chars().count();
    t.click(u16::try_from(before).unwrap(), row).unwrap();
    t.wait_until(|s| label_rows(s).contains(&"[x] Trips".to_owned()))
        .unwrap();
    t.send(Key::Enter).unwrap();
    wait_for(|| server.subjects("Trips") == ["Newest"]);
    quit(t);
}

#[test]
fn in_trash_and_spam_no_labels_open() {
    let server = gmail();
    server.add_folder(
        "[Gmail]/Spam",
        &["\\Junk"],
        vec![message("Eve", "Prize", 4)],
    );
    server.deliver_to(TRASH, message("Dan", "Binned", 5));
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    for (folder, body) in [("Trash", "Body of Binned"), ("Spam", "Body of Prize")] {
        show_until(&mut t, folder, &format!(" {folder} · "), body);
        t.send(Key::Char('t')).unwrap();
        let said = format!("no Labels in {folder}");
        let screen = t.snapshot_after(|s| hint_line(s).contains(&said)).unwrap();
        assert!(labeller(&screen).is_empty(), "{screen}");
    }

    quit(t);
}

#[test]
fn another_server_has_no_labels_to_open() {
    let server = FakeImap::start(vec![message("Alice", "Rent", 1)]);
    server.without_gmail();
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Body of Rent")).unwrap();
    t.send(Key::Char('t')).unwrap();
    let screen = t
        .snapshot_after(|s| hint_line(s).contains("only Gmail has Labels"))
        .unwrap();
    quit(t);
    assert!(labeller(&screen).is_empty(), "{screen}");
}

fn pick_two(t: &mut Terminal) {
    t.send(Key::Char('J')).unwrap();
    t.wait_until(|s| hint_line(s).contains("2 picked")).unwrap();
}

/// The Labels the Cache has on the Inbox's Messages, with their subjects.
fn cached_labels(home: &Home) -> Vec<(String, String)> {
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    let mut statement = cache
        .prepare(
            "SELECT m.subject, l.name FROM message m
             JOIN label l ON l.account = m.account AND l.key = m.body_key
             WHERE m.mailbox = 'INBOX' ORDER BY 1, 2",
        )
        .unwrap();
    let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)));
    rows.unwrap().collect::<Result<_, _>>().unwrap()
}

// Each Message goes back to its own Labels and its own row; the stalled
// resync is not what brings the rows back.
#[test]
fn a_refused_change_of_two_messages_is_dropped_for_each() {
    let server = gmail();
    server.label(FIRST_UID + 1, "Trips");
    let home = Home::for_server(&server);
    let mut t = in_bills(&server, &home);
    let before = cached_labels(&home);
    server.refuse(Refusal::Store);
    server.stall(Stall::Unseen);
    pick_two(&mut t);
    tick(&mut t, "bil", "[x] Bills");
    wait_for(|| stores(&server).len() == 1);
    wait_for(|| cached(&home, "SELECT count(*) FROM label_change") == 0);
    let held = "SELECT count(*) FROM message WHERE mailbox = 'Bills'";
    assert_eq!(cached(&home, held), 2);
    assert_eq!(cached_labels(&home), before);
    t.wait_until(|s| listed(s, "Newest") && listed(s, "Middle"))
        .unwrap();
    server.release();
    quit(t);
}

// The server does not say what the Messages have, so each change is undone.
#[test]
fn a_change_refused_with_no_word_of_the_labels_is_taken_back() {
    let server = gmail();
    server.label(FIRST_UID + 2, "Trips");
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    // By the `STORE`, the Messages are found in All Mail.
    server.stall(Stall::Store);
    tick(&mut t, "bil", "[ ] Bills");
    wait_for(|| stores(&server).len() == 1);
    server.refuse(Refusal::Store);
    server.also_refuse(Refusal::FetchIn(ALL_MAIL));
    server.release();
    wait_for(|| cached(&home, "SELECT count(*) FROM label_change") == 0);
    t.wait_until(|s| labelled(s, "Carol", " Trips") && !listed(s, "Bills"))
        .unwrap();
    quit(t);
    assert_eq!(stores(&server).len(), 1);
}

/// Whether Postal has asked for the Labels since its last `STORE` of one.
fn asks_after_a_store(server: &FakeImap) -> bool {
    let commands = server.commands();
    let stored = commands.iter().rposition(|c| c.contains("X-GM-LABELS (\""));
    stored.is_some_and(|at| commands[at..].iter().any(|c| c.ends_with("X-GM-LABELS)")))
}

// A lost connection is no answer: the change waits for the next one.
#[test]
fn a_change_cut_off_as_it_is_taken_back_is_sent_again() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    server.refuse(Refusal::Store);
    server.stall(Stall::Store);
    tick(&mut t, "bil", "[ ] Bills");
    wait_for(|| stores(&server).len() == 1);
    server.stall(Stall::Fetch);
    wait_for(|| asks_after_a_store(&server));
    server.fail(Outage::Offline);
    server.accept();
    server.release();
    server.recover();
    wait_for(|| server.subjects("Bills") == ["Newest"]);
    t.wait_until(|s| labelled(s, "Carol", " Bills")).unwrap();
    quit(t);
}

// Labels are stored through All Mail, which Gmail's settings can hide.
#[test]
fn without_all_mail_a_change_is_taken_back_and_a_toast_says_so() {
    let server = FakeImap::start(vec![message("Carol", "Newest", 3)]);
    server.add_folder("Bills", &[], Vec::new());
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    tick(&mut t, "bil", "[ ] Bills");
    t.wait_until(|s| hint_line(s).contains("no All Mail Folder") && !listed(s, "Bills"))
        .unwrap();
    assert_eq!(cached(&home, "SELECT count(*) FROM label_change"), 0);
    quit(t);
    assert_eq!(stores(&server), Vec::<String>::new());
}

// As with a Delete, for a Move that names Trash itself.
#[test]
fn a_label_put_on_before_a_move_to_trash_is_not_refused() {
    let server = gmail();
    let home = Home::for_server(&server);
    quit(ready(&server, &home, "Newest"));
    server.fail(Outage::Offline);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();
    tick(&mut t, "bil", "[ ] Bills");
    t.send(Key::Char('m')).unwrap();
    t.wait_until(|s| !move_rows(s).is_empty()).unwrap();
    t.send_str("trash").unwrap();
    t.wait_until(|s| {
        move_rows(s)
            .first()
            .is_some_and(|row| row.starts_with("Trash"))
    })
    .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| !listed(s, "Newest")).unwrap();
    server.recover();
    wait_for(|| server.subjects(TRASH) == ["Newest"]);
    quit(t);
    assert_eq!(stores(&server).len(), 1);
}

// Each Label put on shows the Message in its Folder before that is opened.
#[test]
fn every_label_put_on_at_once_has_its_folder_read_again() {
    let server = gmail();
    server.label(FIRST_UID, "Bills");
    server.label(FIRST_UID, "Trips");
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    for label in ["Bills", "Trips"] {
        show_until(&mut t, label, &format!(" {label} · "), "Body of Oldest");
    }

    show_until(&mut t, "inbox", " Inbox · ", "Body of Newest");
    open(&mut t);
    for (query, row) in [("bil", "[ ] Bills"), ("tri", "[ ] Trips")] {
        find(&mut t, query, row);
        t.send(Key::Tab).unwrap();
        t.wait_until(|s| label_rows(s).len() == 3).unwrap();
    }

    t.send(Key::Enter).unwrap();
    for label in ["Bills", "Trips"] {
        let held = format!("SELECT count(*) FROM message WHERE mailbox = '{label}'");
        wait_for(|| cached(&home, &held) == 2);
    }

    quit(t);
}

// The refusal of a change undone since is no longer of any use: the row the
// next Undo needs stays.
#[test]
fn a_refusal_of_a_change_taken_back_since_leaves_its_undo() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = in_bills(&server, &home);
    tick(&mut t, "bil", "[x] Bills");
    wait_for(|| server.subjects("Bills") == ["Middle"]);
    wait_for(|| cached(&home, "SELECT count(*) FROM moved WHERE at_away") == 1);

    server.refuse(Refusal::Store);
    server.stall(Stall::Store);
    t.send(Key::Char('u')).unwrap();
    t.wait_until(|s| listed(s, "Newest")).unwrap();
    wait_for(|| stores(&server).len() == 2);
    tick(&mut t, "bil", "[x] Bills");
    t.wait_until(|s| !listed(s, "Newest")).unwrap();
    server.stall(Stall::Fetch);
    wait_for(|| asks_after_a_store(&server));
    server.accept();
    server.release();
    wait_for(|| cached(&home, "SELECT count(*) FROM label_change") == 0);
    assert_eq!(cached(&home, "SELECT count(*) FROM moved"), 1);
    quit(t);
}

/// Gmail with one Message and `labels`, its popup open.
fn popup_of(labels: &[&str], size: (u16, u16)) -> (FakeImap, Home, Terminal) {
    let server = FakeImap::start(vec![message("Carol", "Newest", 3)]);
    for label in labels {
        server.add_folder(label, &[], Vec::new());
    }

    server.add_all_mail(ALL_MAIL);
    let home = Home::for_server(&server);
    quit(ready(&server, &home, "Newest"));
    let mut t = home
        .terminal()
        .size(size.0, size.1)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Newest")).unwrap();
    open(&mut t);
    (server, home, t)
}

#[test]
fn the_popup_scrolls_with_the_selected_label() {
    let names: Vec<String> = (0..40).map(|n| format!("Label {n:02}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (_server, _home, mut t) = popup_of(&names, (100, 30));
    let shown = label_rows(&t.screen()).len();
    for _ in 0..shown {
        t.send(Key::Down).unwrap();
    }

    // The first row past the box is its last one now.
    let row = format!("[ ] Label {shown:02}");
    t.wait_until(|s| label_rows(s).last() == Some(&row))
        .unwrap();
    escape(&mut t, |s| labeller(s).is_empty());
    quit(t);
}

// The scrollbar's column and the blank before the border stay clear.
#[test]
fn a_label_too_long_for_the_popup_is_cut_inside_it() {
    let name = "L".repeat(60);
    let (_server, _home, mut t) = popup_of(&[&name], (100, 30));
    let cut = format!("[ ] {}…", "L".repeat(42));
    assert_eq!(label_rows(&t.screen()), [cut], "{}", t.screen());
    escape(&mut t, |s| labeller(s).is_empty());
    quit(t);
}

// The keys go before the last row of Labels does.
#[test]
fn a_popup_too_short_for_its_keys_shows_labels_instead() {
    for (rows, keys) in [(7, false), (8, true)] {
        let (_server, _home, mut t) = popup_of(&["Bills", "Trips"], (100, rows));
        let screen = t.screen();
        assert_eq!(screen.contains("esc cancel"), keys, "{screen}");
        assert!(screen.contains("Bills"), "{screen}");
        escape(&mut t, |s| labeller(s).is_empty());
        quit(t);
    }
}
