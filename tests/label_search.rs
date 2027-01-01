//! Search by `label:`, over every cached Message and not the Label's Folder.
//! See ADR 0031 and ADR 0049.

use crate::support;

use serde_json::Value;
use support::{
    fake_imap::{FIRST_UID, FakeImap},
    home::Home,
    picker::wait_picked,
    postal, quit,
    screen::list,
    search::{ends, message},
};
use termlens::Key;

/// `Работа` in modified UTF-7.
const WORK: &str = "&BCAEMAQxBD4EQgQw-";

/// An Inbox whose Messages carry the Labels below, newest last.
fn labelled() -> FakeImap {
    let messages = [
        ("Rent", "Payments"),
        ("Servers", "Payments/Halden Hosting"),
        ("Archive", "Payments Old"),
        ("Plan", WORK),
        ("Lunch", ""),
    ];
    let inbox = (1..).zip(messages).map(|(day, (subject, _))| {
        let date = format!("2024-03-{day:02}T09:00:00Z");
        message("Ada", subject, &date, "Engine notes")
    });
    let server = FakeImap::start(inbox.collect());
    for (uid, (_, label)) in (FIRST_UID..).zip(messages) {
        if !label.is_empty() {
            server.add_folder(label, &[], Vec::new());
            server.label(uid, label);
        }
    }

    // On two Messages, one of them under `Payments` already.
    server.add_folder("Bills", &[], Vec::new());
    server.label(FIRST_UID, "Bills");
    server.label(FIRST_UID + 4, "Bills");
    server
}

fn run(home: &Home, args: &[&str]) -> Vec<u8> {
    let output = home
        .command(env!("CARGO_BIN_EXE_postal"))
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    output.stdout
}

fn found(home: &Home, query: &str) -> Vec<String> {
    let rows = run(home, &["message", "search", query, "--json"]);
    let rows: Vec<Value> = serde_json::from_slice(&rows).unwrap();
    rows.iter()
        .map(|row| row["subject"].as_str().unwrap().to_owned())
        .collect()
}

// Only the Inbox is synced, so no Label's Folder holds a Message.
#[test]
fn a_label_finds_the_mail_under_it_and_its_sub_labels() {
    let server = labelled();
    let home = Home::for_server(&server);
    run(&home, &["folder", "sync"]);

    for (query, subjects) in [
        ("label:Payments", &["Servers", "Rent"][..]),
        ("label:pAYMENTS", &["Servers", "Rent"]),
        ("label:\"payments/halden hosting\"", &["Servers"]),
        ("label:\"Payments Old\"", &["Archive"]),
        ("label:РАБОТА", &["Plan"]),
        ("label:pay", &[]),
        // On the way from a Label to its sub-label.
        ("label:payments/", &["Servers", "Rent"]),
        (
            "label:payments is:read -has:attachment",
            &["Servers", "Rent"],
        ),
        ("label:payments is:unread", &[]),
        ("-label:payments", &["Lunch", "Plan", "Archive"]),
        // A Message has several Labels, so two narrow it, unlike two `in:`.
        ("label:payments label:bills", &["Rent"]),
        ("label:bills -label:payments", &["Lunch"]),
        ("engine label:payments", &["Servers", "Rent"]),
        ("engine -label:payments -lunch", &["Plan", "Archive"]),
        ("label:payments before:2024-03-02", &["Rent"]),
        ("label:payments subject:servers in:inbox", &["Servers"]),
        ("rent label:", &["Rent"]),
        ("in:payments", &[]),
    ] {
        assert_eq!(found(&home, query), subjects, "{query}");
    }
}

#[test]
fn the_menu_suggests_labels_and_the_one_taken_is_searched() {
    let server = labelled();
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| list(s).contains("Lunch") && list(s).contains("Rent"))
        .unwrap();
    wait_picked(&mut t, "Bills 2");

    t.send(Key::Char('/')).unwrap();
    t.send_str("lab").unwrap();
    t.wait_until(|s| s.contains("one Label and its sub-labels"))
        .unwrap();
    t.send(Key::Tab).unwrap();
    t.wait_until(|s| ends(s, "/label:")).unwrap();
    t.send(Key::Enter).unwrap();
    // By name, and the Inbox is no Label.
    let screen = t
        .snapshot_after(|s| s.contains("│ Bills") && s.contains("│ Работа"))
        .unwrap();
    assert!(!screen.contains("│ Inbox "), "{screen}");

    t.send_str("halden").unwrap();
    t.wait_until(|s| ends(s, "halden") && !s.contains("│ Bills"))
        .unwrap();
    t.send(Key::Tab).unwrap();
    let screen = t
        .snapshot_after(|s| {
            ends(s, "/label:\"Payments/Halden Hosting\"") && !list(s).contains("Lunch")
        })
        .unwrap();
    assert!(list(&screen).contains("Servers"), "{screen}");
    assert!(!list(&screen).contains("Rent"), "{screen}");
    quit(t);
}

// Elsewhere a Folder is no Label, so `label:` has none to suggest.
#[test]
fn the_menu_suggests_no_labels_off_gmail() {
    let server = FakeImap::start(vec![message(
        "Ada",
        "Plan",
        "2024-03-01T09:00:00Z",
        "Engine notes",
    )]);
    server.without_gmail();
    server.add_folder("Projects", &[], Vec::new());
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Engine notes")).unwrap();
    wait_picked(&mut t, "Projects 0");

    t.send(Key::Char('/')).unwrap();
    t.send_str("in:pro").unwrap();
    t.wait_until(|s| s.contains("│ Projects")).unwrap();
    for _ in 0.."in:pro".len() {
        t.send(Key::Backspace).unwrap();
    }

    t.send_str("label:pro").unwrap();
    let screen = t
        .snapshot_after(|s| ends(s, "/label:pro") && s.contains("no matches"))
        .unwrap();
    assert!(!screen.contains("│ Projects"), "{screen}");
    quit(t);
}
