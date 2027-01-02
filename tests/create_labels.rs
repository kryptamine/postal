//! Labels made from the popup `t` opens, by the fake server's `X-GM-LABELS`,
//! which makes one on its first `STORE`, as Gmail does. See ADR 0049.

use crate::support;

use support::{
    escape,
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage, Outage, Refusal, Stall},
    home::Home,
    log_says,
    picker::{label_keys, label_rows, labeller, picked, wait_picked},
    quit,
    screen::hint_line,
    wait_for,
};
use termlens::{Key, Screen, Terminal};

const LISTED: &str = "SELECT count(*) FROM mailbox WHERE name = 'Receipts'";

/// Gmail with one Message in the Inbox, and the Labels `Bills` and `Trips`.
fn gmail() -> FakeImap {
    let message = FakeMessage::new("Carol", "Newest", "2024-03-03T09:00:00Z");
    let server = FakeImap::start(vec![message.body(FakeBody::plain("Body of Newest"))]);
    for label in ["Trips", "Bills"] {
        server.add_folder(label, &[], Vec::new());
    }

    server.add_all_mail("[Gmail]/All Mail");
    server
}

fn postal(home: &Home) -> Terminal {
    let mut t = home
        .terminal()
        .size(140, 30)
        .env("POSTAL_LABEL_POLL", "1")
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();
    t
}

/// With the Folders listed, All Mail cached and the sync idling.
fn ready(server: &FakeImap, home: &Home) -> Terminal {
    let t = postal(home);
    wait_for(|| log_says(home, "read the Labels of every Message"));
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    t
}

/// Opens the popup and types `name`, until its rows read `rows`.
fn find(t: &mut Terminal, name: &str, rows: &[&str]) {
    t.send(Key::Char('t')).unwrap();
    t.wait_until(|s| !label_rows(s).is_empty()).unwrap();
    t.send_str(name).unwrap();
    t.wait_until(|s| label_rows(s) == rows).unwrap();
}

/// Makes the Label `name`, which no other resembles, and puts it on.
fn create(t: &mut Terminal, name: &str) {
    find(t, name, &[&format!("+ Create \"{name}\"")]);
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| labeller(s).is_empty()).unwrap();
}

fn made(server: &FakeImap, folder: &str) -> bool {
    server.lists(folder) && server.subjects(folder) == ["Newest"]
}

/// What was stored, each Label with its sign.
fn stored(server: &FakeImap) -> Vec<String> {
    let commands = server.commands().into_iter();
    let stores = commands.filter_map(|c| {
        let (_, store) = c.split_once("UID STORE ")?;
        Some(store.split_once(' ')?.1.replace("X-GM-LABELS ", ""))
    });
    stores.collect()
}

/// The colour of the dot before `name` in the popup.
fn dot(screen: &Screen, name: &str) -> String {
    let named = format!("● {name}");
    let mut rows = (0..screen.rows()).map(|y| (y, screen.row_text(y)));
    let (y, row) = rows.find(|(_, row)| row.contains(&named)).unwrap();
    let before = row.split(&named).next().unwrap();
    let column = u16::try_from(before.chars().count()).unwrap();
    format!("{:?}", screen.cell(y, column).unwrap().style().fg)
}

fn cached(home: &Home, sql: &str) -> i64 {
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    cache.query_row(sql, [], |row| row.get(0)).unwrap()
}

#[test]
fn enter_creates_the_label_typed_and_puts_it_on() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    create(&mut t, "Receipts");
    t.wait_until(|s| hint_line(s).contains("labeled Receipts · u to undo"))
        .unwrap();
    wait_for(|| made(&server, "Receipts"));

    // Undo takes it off the Message, and Gmail keeps the Label.
    t.send(Key::Char('u')).unwrap();
    wait_for(|| server.subjects("Receipts").is_empty());
    find(&mut t, "receipts", &["[ ] Receipts"]);
    quit(t);
    assert_eq!(stored(&server), ["+(\"Receipts\")", "-(\"Receipts\")"]);
}

#[test]
fn a_label_is_offered_only_when_none_has_the_name_typed() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    // Last, so `Enter` still takes the one found.
    find(&mut t, "bill", &["[ ] Bills", "+ Create \"bill\""]);
    escape(&mut t, |s| labeller(s).is_empty());
    find(&mut t, "BILLS", &["[ ] Bills"]);
    escape(&mut t, |s| labeller(s).is_empty());

    // Gmail's own, and a sub-label not typed out yet.
    for name in [
        "\\Inbox",
        "inbox",
        "[Gmail]/Starred",
        "Work/",
        "Work//Plans",
    ] {
        t.send(Key::Char('t')).unwrap();
        t.wait_until(|s| !label_rows(s).is_empty()).unwrap();
        t.send_str(name).unwrap();
        t.wait_until(|s| {
            let popup = labeller(s);
            popup.first().is_some_and(|query| query.ends_with(name))
                && popup.iter().any(|row| row == "no matches")
        })
        .unwrap();
        escape(&mut t, |s| labeller(s).is_empty());
    }

    quit(t);
}

#[test]
fn tab_ticks_a_new_label_and_leaves_the_popup_open_for_more() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    find(&mut t, "Receipts", &["+ Create \"Receipts\""]);
    t.send(Key::Tab).unwrap();
    t.wait_until(|s| label_rows(s) == ["[ ] Bills", "[x] Receipts", "[ ] Trips"])
        .unwrap();
    t.send_str("Kestrel").unwrap();
    t.wait_until(|s| label_rows(s) == ["+ Create \"Kestrel\""])
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| hint_line(s).contains("Labels changed · u to undo"))
        .unwrap();
    wait_for(|| made(&server, "Receipts"));
    wait_for(|| made(&server, "Kestrel"));
    quit(t);
}

// What `Enter` does depends on the ticks: the popup says it beforehand.
#[test]
fn the_popup_says_what_its_keys_do_as_it_stands() {
    let server = gmail();
    server.label(FIRST_UID, "Trips");
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    let mut says = |key: Option<Key>, typed: &str, keys: &str| {
        if let Some(key) = key {
            t.send(key).unwrap();
        }

        t.send_str(typed).unwrap();
        t.wait_until(|s| label_keys(s) == keys).unwrap();
    };

    let open = Some(Key::Char('t'));
    says(open, "", "enter close · tab remove · esc cancel");
    says(Some(Key::Down), "", "enter add · tab select · esc cancel");
    says(
        None,
        "Kestrel",
        "enter create and add · tab select · esc cancel",
    );
    says(
        Some(Key::Tab),
        "",
        "enter save 1 change · tab unselect · esc cancel",
    );
    says(
        None,
        "Receipts",
        "enter save 2 changes · tab select · esc cancel",
    );
    says(None, "//", "enter save 1 change · esc cancel");
    escape(&mut t, |s| labeller(s).is_empty());
    quit(t);
}

// The server has made it meanwhile, under a name of another case.
#[test]
fn a_tick_goes_over_to_the_label_as_the_server_spells_it() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    // Holds back the list of Folders the popup asks for.
    server.stall(Stall::Store);
    t.send(Key::Char('*')).unwrap();
    wait_for(|| server.commands().iter().any(|c| c.contains("\\Flagged")));
    find(&mut t, "receipts", &["+ Create \"receipts\""]);
    t.send(Key::Tab).unwrap();
    t.wait_until(|s| label_rows(s) == ["[ ] Bills", "[x] receipts", "[ ] Trips"])
        .unwrap();
    server.add_folder("Receipts", &[], Vec::new());
    server.release();
    t.wait_until(|s| label_rows(s) == ["[ ] Bills", "[x] Receipts", "[ ] Trips"])
        .unwrap();
    t.send(Key::Enter).unwrap();
    wait_for(|| made(&server, "Receipts"));
    quit(t);
    assert!(!server.lists("receipts"));
}

#[test]
fn a_sub_label_takes_the_colour_of_its_parent() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    t.send(Key::Char('t')).unwrap();
    // Not the selected row, whose colours are its own.
    let screen = t.snapshot_after(|s| label_rows(s).len() == 2).unwrap();
    let parent = dot(&screen, "Trips");
    t.send_str("Trips/Oslo").unwrap();
    t.wait_until(|s| label_rows(s) == ["+ Create \"Trips/Oslo\""])
        .unwrap();
    t.send(Key::Tab).unwrap();
    t.wait_until(|s| label_rows(s).contains(&"[x] Trips/Oslo".to_owned()))
        .unwrap();
    t.send(Key::Up).unwrap();
    t.wait_until(|s| dot(s, "Trips/Oslo") == parent).unwrap();
    t.send(Key::Enter).unwrap();
    wait_for(|| made(&server, "Trips/Oslo"));
    quit(t);
}

#[test]
fn a_name_reaches_the_server_as_typed() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    // Modified UTF-7, the last one past U+FFFF: RFC 3501 5.1.3.
    let names = [
        ("The \"new\" flat", "The \"new\" flat"),
        ("R&D", "R&-D"),
        ("Привет/Дом", "&BB8EQAQ4BDIENQRC-/&BBQEPgQ8-"),
        ("Дом\\Сад", "&BBQEPgQ8-\\&BCEEMAQ0-"),
        ("Fun 𝔸", "Fun &2DXdOA-"),
    ];
    for (name, folder) in names {
        create(&mut t, name);
        wait_for(|| made(&server, folder));
        // Read back, it is the Label typed.
        t.send(Key::Char('t')).unwrap();
        t.wait_until(|s| label_rows(s).contains(&format!("[x] {name}")))
            .unwrap();
        escape(&mut t, |s| labeller(s).is_empty());
    }

    quit(t);
}

#[test]
fn the_server_making_a_label_lists_its_folder() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    find(&mut t, "Receipts", &["+ Create \"Receipts\""]);
    // The popup asks for the Folders itself: that is to be over.
    wait_for(|| {
        let commands = server.commands();
        let counted = commands.iter().rposition(|c| c.starts_with("STATUS"));
        counted.is_some_and(|at| commands[at..].iter().any(|c| c == "IDLE"))
    });
    t.send(Key::Enter).unwrap();
    wait_for(|| cached(&home, LISTED) == 1);
    wait_picked(&mut t, "Receipts 1");
    quit(t);
}

#[test]
fn a_new_label_is_in_the_popup_before_the_server_has_it() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    server.stall(Stall::Store);
    create(&mut t, "Receipts");
    wait_for(|| stored(&server).len() == 1);
    find(&mut t, "receipts", &["[x] Receipts"]);
    escape(&mut t, |s| labeller(s).is_empty());
    assert_eq!(cached(&home, LISTED), 0);
    server.release();
    quit(t);
}

#[test]
fn a_label_made_offline_reaches_the_server_on_reconnecting() {
    let server = gmail();
    let home = Home::for_server(&server);
    quit(ready(&server, &home));
    server.fail(Outage::Offline);

    let mut t = postal(&home);
    create(&mut t, "Receipts");
    find(&mut t, "receipts", &["[x] Receipts"]);
    escape(&mut t, |s| labeller(s).is_empty());
    quit(t);

    let mut t = postal(&home);
    find(&mut t, "receipts", &["[x] Receipts"]);
    escape(&mut t, |s| labeller(s).is_empty());
    server.recover();
    wait_for(|| made(&server, "Receipts"));
    quit(t);
}

#[test]
fn a_name_gmail_refuses_is_dropped_and_a_toast_says_so() {
    let server = gmail();
    server.refuse(Refusal::Label("Chats"));
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    find(&mut t, "Chats", &["+ Create \"Chats\""]);
    t.send(Key::Tab).unwrap();
    t.wait_until(|s| label_rows(s).contains(&"[x] Chats".to_owned()))
        .unwrap();
    // One refused leaves the rest of the change.
    t.send_str("Receipts").unwrap();
    t.wait_until(|s| label_rows(s) == ["+ Create \"Receipts\""])
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| hint_line(s).contains("Gmail refused the Label Chats"))
        .unwrap();
    wait_for(|| made(&server, "Receipts"));
    find(&mut t, "Chats", &["+ Create \"Chats\""]);
    escape(&mut t, |s| labeller(s).is_empty());
    t.send(Key::Char('f')).unwrap();
    t.wait_until(|s| picked(s).iter().any(|row| row.starts_with("Receipts")))
        .unwrap();
    assert_eq!(cached(&home, "SELECT count(*) FROM label_change"), 0);
    assert_eq!(
        cached(&home, "SELECT count(*) FROM label WHERE name = 'Chats'"),
        0
    );
    quit(t);
}

// Cut off is not refused: the Label is made on the next connection.
#[test]
fn a_connection_lost_as_a_label_is_made_refuses_nothing() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    server.stall(Stall::Store);
    create(&mut t, "Receipts");
    wait_for(|| stored(&server).len() == 1);
    server.fail(Outage::Offline);
    wait_for(|| log_says(&home, "retrying in"));
    let screen = t
        .snapshot_after(|s| s.contains("offline") || s.contains("refused"))
        .unwrap();
    assert!(!screen.contains("refused"), "{screen}");
    server.release();
    server.recover();
    wait_for(|| made(&server, "Receipts"));
    quit(t);
}
