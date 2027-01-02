//! The Labels of a Gmail Message, read from `X-GM-LABELS`, on its card, in
//! its header and in what the commands print. See ADR 0049.

use crate::support;

use std::ops::Range;

use serde_json::{Value, json};
use support::{
    card,
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage},
    home::Home,
    picker::show_until,
    quit, wait_for,
};
use termlens::{Color, Key, Screen, Style, Terminal};

/// Wide enough for two short Labels beside a Snippet.
const WIDE: (u16, u16) = (140, 30);

fn message(sender: &'static str, subject: &str, day: u32) -> FakeMessage {
    FakeMessage::new(sender, subject, &format!("2024-03-{day:02}T09:00:00Z"))
        .body(FakeBody::plain(&format!("Body of {subject}")))
}

/// Gmail with `messages` in the Inbox and each of `labels` listed.
fn gmail(messages: Vec<FakeMessage>, labels: &[&str]) -> FakeImap {
    let server = FakeImap::start(messages);
    for label in labels {
        server.add_folder(label, &[], Vec::new());
    }

    server
}

fn postal(home: &Home, (cols, rows): (u16, u16)) -> Terminal {
    home.terminal()
        .size(cols, rows)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

/// The last row of the card whose senders' row names `sender`.
fn last_row(screen: &Screen, sender: &str) -> String {
    let row = card::row_of(screen, sender).unwrap();
    card::text(screen, row + 2)
}

/// The header's row of Labels, without the word.
fn header(screen: &Screen) -> Option<String> {
    (0..screen.rows()).find_map(|row| {
        let text = screen.row_text(row);
        let (_, labels) = text.split_once("Labels  ")?;
        Some(labels.trim_end_matches(['│', ' ']).trim().to_owned())
    })
}

/// The style of each `name` on screen, the card's before the header's.
fn styles(screen: &Screen, name: &str) -> Vec<Style> {
    let first = name.chars().next().unwrap();
    let columns: Range<u16> = 0..screen.cols();
    (0..screen.rows())
        .flat_map(|row| columns.clone().map(move |col| (row, col)))
        .filter(|&(row, col)| {
            let text = screen.row_text(row);
            text.chars().nth(col.into()) == Some(first)
                && text
                    .chars()
                    .skip(col.into())
                    .collect::<String>()
                    .starts_with(name)
        })
        .map(|(row, col)| *screen.cell(row, col).unwrap().style())
        .collect()
}

fn json(home: &Home, args: &[&str]) -> Vec<Value> {
    let output = command(home, args, "--json");
    serde_json::from_str(&output).unwrap()
}

fn command(home: &Home, args: &[&str], flag: &str) -> String {
    let output = home
        .command(env!("CARGO_BIN_EXE_postal"))
        .args(args)
        .args((!flag.is_empty()).then_some(flag))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

// The Thread's Messages each bring their own, named once by the last part;
// the header names those of the selected Message in full.
#[test]
fn a_card_shows_two_labels_and_counts_the_rest() {
    let server = gmail(
        vec![
            message("Alice", "Plans", 1).in_thread(0),
            message("Bob", "Re: Plans", 2).in_thread(0),
            message("Carol", "Lunch", 3),
        ],
        &["Work/Ada", "Bills", "Trips"],
    );
    for (uid, label) in [(0, "Work/Ada"), (0, "Bills"), (1, "Bills"), (1, "Trips")] {
        server.label(FIRST_UID + uid, label);
    }

    let home = Home::for_server(&server);
    let mut t = postal(&home, WIDE);
    t.wait_until(|s| s.contains("Body of Lunch")).unwrap();
    t.send(Key::Char('j')).unwrap();
    let screen = t
        .snapshot_after(|s| header(s).is_some() && s.contains("Bills"))
        .unwrap();
    quit(t);

    let row = last_row(&screen, "Alice, Bob");
    assert!(row.ends_with(" Bills   Trips  +1"), "{row}\n{screen}");
    assert!(row.starts_with("Body of"), "{row}\n{screen}");
    assert_eq!(last_row(&screen, "Carol"), "Body of Lunch", "{screen}");
    assert_eq!(header(&screen).unwrap(), "Bills   Trips", "{screen}");
}

// `X-GM-LABELS` leaves out the open Folder's Label, which Postal adds: the
// header shows it, in the next Folder too, and the card only its others.
#[test]
fn the_shown_folders_label_is_on_the_header_alone() {
    let server = gmail(
        vec![message("Alice", "Rent", 1), message("Bob", "Lunch", 2)],
        &["Payments", "Payments/Flat"],
    );
    server.label(FIRST_UID, "Payments");
    server.label(FIRST_UID, "Payments/Flat");
    let home = Home::for_server(&server);
    let mut t = postal(&home, WIDE);
    t.wait_until(|s| s.contains("Body of Lunch")).unwrap();
    show_until(&mut t, "payments", "Payments", "Body of Rent");
    let both = |s: &Screen| header(s).as_deref() == Some("Payments   Payments/Flat");
    let screen = t.snapshot_after(both).unwrap();
    let row = last_row(&screen, "Alice");
    assert!(row.ends_with(" Flat"), "{row}\n{screen}");
    assert!(!row.contains("Payments"), "{row}\n{screen}");

    // In a Search no Folder is shown, so the card names every one.
    t.send(Key::Char('/')).unwrap();
    t.send_str("rent").unwrap();
    t.wait_until(|s| last_row(s, "Alice").ends_with(" Payments   Flat"))
        .unwrap();
    quit(t);
}

#[test]
fn gmails_own_labels_are_not_shown() {
    let server = gmail(vec![message("Alice", "Rent", 1).starred()], &["Bills"]);
    server.add_folder("[Gmail]/Important", &["\\Important"], Vec::new());
    server.add_folder("[Gmail]/Starred", &["\\Flagged"], Vec::new());
    for label in ["[Gmail]/Important", "[Gmail]/Starred", "Bills"] {
        server.label(FIRST_UID, label);
    }

    let home = Home::for_server(&server);
    let mut t = postal(&home, WIDE);
    let shown = |s: &Screen| s.contains("Body of Rent") && header(s).as_deref() == Some("Bills");
    t.wait_until(shown).unwrap();
    // Opened itself, its own name is no Label either.
    show_until(&mut t, "important", "[Gmail]/Important", "Body of Rent");
    t.wait_until(shown).unwrap();
    quit(t);
}

// A sub-label has its parent's colour, on the card and in the header, and
// the next run the same, as no hash is seeded.
#[test]
fn the_colour_comes_from_the_top_level_name() {
    let server = gmail(
        vec![message("Alice", "Rent", 1), message("Bob", "Lunch", 2)],
        &["Payments", "Payments/Flat", "Trips"],
    );
    server.label(FIRST_UID, "Payments");
    server.label(FIRST_UID, "Trips");
    server.label(FIRST_UID + 1, "Payments/Flat");
    let home = Home::for_server(&server);
    let tints = || {
        let mut t = postal(&home, WIDE);
        let screen = t
            .snapshot_after(|s| {
                let tint = |name| styles(s, name).first().map(|style| style.bg);
                // Both are grey until the server lists them.
                s.contains("Body of Lunch")
                    && styles(s, "Trips").len() == 1
                    && tint("Trips") != tint(" Payments ")
            })
            .unwrap();
        quit(t);
        // Bob's card is the selected one, and his header names the Label.
        let [card, full] = styles(&screen, "Flat")[..] else {
            panic!("{screen}");
        };

        let parent = styles(&screen, " Payments ")[0];
        assert!(!card.reverse, "{screen}");
        [card, full, parent, styles(&screen, "Trips")[0]].map(|style| style.bg)
    };

    let [card, full, parent, other] = tints();
    assert!(matches!(card, Color::Rgb(..)), "{card:?}");
    assert_eq!([full, parent], [card, card]);
    assert_ne!(other, card);
    assert_eq!(tints(), [card, full, parent, other]);
}

// Without colour a Label is a block: reversed on a plain card, and plain
// on the selected one, which is reversed.
#[test]
fn no_color_keeps_a_label_apart() {
    let server = gmail(
        vec![message("Alice", "Rent", 1), message("Bob", "Lunch", 2)],
        &["Bills"],
    );
    server.label(FIRST_UID, "Bills");
    server.label(FIRST_UID + 1, "Bills");
    let home = Home::for_server(&server);
    let mut t = home
        .terminal()
        .size(WIDE.0, WIDE.1)
        .env("NO_COLOR", "1")
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    let screen = t
        .snapshot_after(|s| s.contains("Body of Lunch") && styles(s, "Bills").len() == 3)
        .unwrap();
    quit(t);
    let reversed = styles(&screen, "Bills")
        .iter()
        .map(|style| style.reverse)
        .collect::<Vec<_>>();
    // The header's, on the first rows, comes between the two cards'.
    let selected = reversed.iter().filter(|&&reverse| !reverse).count();
    assert_eq!(selected, 1, "{reversed:?}\n{screen}");
    let bob = card::row_of(&screen, "Bob").unwrap();
    let on_card: String = screen.row_text(bob + 2).chars().take(48).collect();
    let column = on_card.split("Bills").next().unwrap().chars().count();
    let column = u16::try_from(column).unwrap();
    assert!(
        !screen.cell(bob + 2, column).unwrap().style().reverse,
        "{screen}"
    );
}

// With no room for two, one and a count; with no room for that one, its
// start; and nothing when the card cannot hold even that.
#[test]
fn a_narrow_card_cuts_its_labels() {
    let server = gmail(
        vec![
            message("Alice", "Rent", 1),
            message("Bob", "Lunch", 2),
            message("Carol", "Dinner", 3),
        ],
        &["Bookkeeping", "Conference travel refunds", "Zoo"],
    );
    for (uid, label) in [
        (0, "Bookkeeping"),
        (0, "Conference travel refunds"),
        (1, "Conference travel refunds"),
        (1, "Zoo"),
    ] {
        server.label(FIRST_UID + uid, label);
    }

    let home = Home::for_server(&server);
    let mut t = postal(&home, (24, 30));
    let screen = t
        .snapshot_after(|s| card::row_of(s, "Alice").is_some() && s.contains("Bookk"))
        .unwrap();
    quit(t);
    assert_eq!(last_row(&screen, "Alice"), "Bookkeeping  +1", "{screen}");
    assert_eq!(last_row(&screen, "Bob"), "Conference t…  +1", "{screen}");
    assert_eq!(last_row(&screen, "Carol"), "Body of Dinner", "{screen}");
}

// The header names in full as many as its one line holds, in Reading too.
#[test]
fn the_header_counts_the_labels_past_its_line() {
    let names = ["Alpha/One", "Bravo/Two", "Charlie/Three", "Delta/Four"];
    let server = gmail(vec![message("Alice", "Rent", 1)], &names);
    for name in names {
        server.label(FIRST_UID, name);
    }

    let home = Home::for_server(&server);
    let mut t = postal(&home, (90, 30));
    let screen = t.snapshot_after(|s| header(s).is_some()).unwrap();
    assert_eq!(
        header(&screen).unwrap(),
        "Alpha/One   Bravo/Two   Charlie/Three  +1",
        "{screen}"
    );
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| {
        s.row_text(0).contains(" 1/1 ")
            && header(s).as_deref() == Some("Alpha/One   Bravo/Two   Charlie/Three   Delta/Four")
    })
    .unwrap();
    quit(t);
}

// A Message its Thread alone brought, from All Mail, has its own too.
#[test]
fn a_message_from_another_folder_shows_its_labels() {
    let server = gmail(
        vec![message("Alice", "Plans", 1).in_thread(0)],
        &["Archived/Trips"],
    );
    server.deliver_to(
        "Archived/Trips",
        message("Bob", "Re: Plans", 2).in_thread(0),
    );
    server.add_all_mail("[Gmail]/All Mail");
    let home = Home::for_server(&server);
    let mut t = postal(&home, WIDE);
    t.wait_until(|s| s.contains("Body of Plans")).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.row_text(0).contains("/2 ")).unwrap();
    t.send(Key::Char('n')).unwrap();
    t.wait_until(|s| s.row_text(0).contains(" 2/2 ")).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| {
        s.contains("Body of Re: Plans") && header(s).as_deref() == Some("Archived/Trips")
    })
    .unwrap();
    quit(t);
}

// Gmail sends a name in modified UTF-7, and escapes what a quoted string
// must; each reads as typed.
#[test]
fn a_name_reads_as_typed() {
    let server = gmail(
        vec![message("Alice", "Rent", 1)],
        &["&BBAEQARFBDgEMg-/&BBQEPgQ8-", "R&-D", "The \"new\" flat"],
    );
    for label in ["&BBAEQARFBDgEMg-/&BBQEPgQ8-", "R&-D", "The \"new\" flat"] {
        server.label(FIRST_UID, label);
    }

    let home = Home::for_server(&server);
    let mut t = postal(&home, WIDE);
    let screen = t.snapshot_after(|s| header(s).is_some()).unwrap();
    quit(t);
    assert_eq!(
        header(&screen).unwrap(),
        "R&D   The \"new\" flat   Архив/Дом",
        "{screen}"
    );
    let listed = json(&home, &["message", "list"]);
    assert_eq!(
        listed[0]["labels"],
        json!(["R&D", "The \"new\" flat", "Архив/Дом"])
    );
}

// `LIST` escapes a quoted name as well: unescaped once, the Folder opens by
// its real name, and the card knows its own Label.
#[test]
fn a_folder_named_with_quotes_opens_and_is_left_off_its_cards() {
    let name = "The \"new\" \\ flat";
    let server = gmail(vec![message("Alice", "Rent", 1)], &[name, "Bills"]);
    server.label(FIRST_UID, name);
    server.label(FIRST_UID, "Bills");
    let home = Home::for_server(&server);
    let mut t = postal(&home, WIDE);
    t.wait_until(|s| s.contains("Body of Rent")).unwrap();
    show_until(&mut t, "flat", name, "Body of Rent");
    let full = format!("Bills   {name}");
    let screen = t
        .snapshot_after(|s| header(s).as_deref() == Some(&full))
        .unwrap();
    quit(t);
    let row = last_row(&screen, "Alice");
    assert!(row.ends_with(" Bills"), "{row}\n{screen}");
}

#[test]
fn the_commands_name_the_labels() {
    let server = gmail(
        vec![
            message("Alice", "Plans", 1).in_thread(0),
            message("Bob", "Re: Plans", 2).in_thread(0),
            message("Carol", "Lunch", 3),
        ],
        &["Work/Ada", "Bills"],
    );
    server.label(FIRST_UID, "Work/Ada");
    server.label(FIRST_UID + 1, "Bills");
    let home = Home::for_server(&server);
    let mut t = postal(&home, WIDE);
    t.wait_until(|s| s.contains("Body of Lunch") && s.contains("Bills"))
        .unwrap();
    quit(t);

    // A Thread's row names those of all its Messages.
    for args in [&["message", "list"][..], &["message", "search", "plans"]] {
        let rows = json(&home, args);
        let plans = rows.iter().find(|row| row["subject"] == "Plans").unwrap();
        assert_eq!(plans["labels"], json!(["Bills", "Work/Ada"]));
        let text = command(&home, args, "");
        let line = text.lines().find(|line| line.contains("Plans")).unwrap();
        assert!(line.contains("  [Bills, Work/Ada]  "), "{text}");
    }

    let rows = json(&home, &["message", "list"]);
    let lunch = rows.iter().find(|row| row["subject"] == "Lunch").unwrap();
    assert_eq!(lunch["labels"], json!([]));
    assert!(!command(&home, &["message", "list"], "").contains("[]"));

    let plans = rows.iter().find(|row| row["subject"] == "Plans").unwrap();
    let show = ["message", "show", plans["message"].as_str().unwrap()];
    assert_eq!(json(&home, &show)[0]["labels"], json!(["Bills"]));
    let text = command(&home, &show, "");
    assert!(text.contains("\nLabels: Bills\n"), "{text}");
    let show = ["message", "show", lunch["message"].as_str().unwrap()];
    let text = command(&home, &show, "");
    assert!(!text.contains("Labels:"), "{text}");
}

// Its Folders are no Labels, whatever they are named.
#[test]
fn another_server_is_asked_for_nothing_and_shows_none() {
    let server = gmail(vec![message("Alice", "Rent", 1)], &[]);
    server.without_gmail();
    server.add_folder("Bills", &[], vec![message("Bob", "Invoice", 2)]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, WIDE);
    t.wait_until(|s| s.contains("Body of Rent")).unwrap();
    show_until(&mut t, "bills", "Bills", "Body of Invoice");
    let screen = t.snapshot_after(|_| true).unwrap();
    quit(t);
    assert_eq!(header(&screen), None, "{screen}");
    let listed = json(&home, &["message", "list", "--folder", "Bills"]);
    assert_eq!(listed[0]["labels"], json!([]));
    let commands = server.commands();
    assert!(
        !commands.iter().any(|c| c.contains("X-GM-")),
        "{commands:?}"
    );
}

#[test]
fn labels_sort_by_letter_whatever_their_case() {
    let names = ["Zoo", "bills", "Trips"];
    let server = gmail(vec![message("Alice", "Rent", 1)], &names);
    for name in names {
        server.label(FIRST_UID, name);
    }

    let home = Home::for_server(&server);
    let mut t = postal(&home, WIDE);
    t.wait_until(|s| header(s).as_deref() == Some("bills   Trips   Zoo"))
        .unwrap();
    quit(t);
}

// At the narrowest list, six columns of a Snippet stay beside the Labels;
// with five left there is none.
#[test]
fn a_snippet_goes_once_its_labels_leave_it_five_columns() {
    let server = gmail(
        vec![message("Alice", "Rent", 1), message("Bob", "Lunch", 2)],
        &["Bills", "Flight"],
    );
    server.label(FIRST_UID, "Bills");
    server.label(FIRST_UID + 1, "Flight");
    let home = Home::for_server(&server);
    let mut t = postal(&home, (20, 30));
    let screen = t
        .snapshot_after(|s| {
            card::row_of(s, "Alice").is_some() && s.contains("Bills") && s.contains("Flight")
        })
        .unwrap();
    quit(t);
    assert_eq!(last_row(&screen, "Alice"), "Body …  Bills", "{screen}");
    assert_eq!(last_row(&screen, "Bob"), "Flight", "{screen}");
}

// Each pair of widths is the last where the Labels stand so and the first
// where they no longer do.
#[test]
fn a_narrow_header_uses_every_column_it_has() {
    let server = gmail(
        vec![message("Alice", "Rent", 1), message("Bob", "Lunch", 2)],
        &["Conference", "Bills", "Trips"],
    );
    for (uid, label) in [(0, "Conference"), (1, "Bills"), (1, "Trips")] {
        server.label(FIRST_UID + uid, label);
    }

    let home = Home::for_server(&server);
    let mut t = postal(&home, WIDE);
    t.wait_until(|s| s.contains("Body of Lunch") && header(s).is_some())
        .unwrap();
    let two = [
        (27, "Bills   Trips"),
        (26, "Bills  +1"),
        (22, "Bills  +1"),
        (21, "Bil…  +1"),
        (19, "B…  +1"),
        (18, ""),
    ];
    let one = [(24, "Conference"), (23, "Conferen…"), (16, "C…"), (15, "")];
    for shown in [&two[..], &one] {
        t.send(Key::Enter).unwrap();
        t.wait_until(|s| s.row_text(0).contains(" 1/1 ")).unwrap();
        for &(cols, labels) in shown {
            t.resize(cols, 30).unwrap();
            // The old frame, cut by the resize, has no right border.
            t.wait_until(|s| {
                s.cols() == cols
                    && s.row_text(28).ends_with('┘')
                    && header(s).as_deref() == Some(labels)
            })
            .unwrap();
        }

        t.resize(WIDE.0, WIDE.1).unwrap();
        t.send(Key::Char('q')).unwrap();
        t.wait_until(|s| s.row_text(0).contains(" Inbox · "))
            .unwrap();
        t.send(Key::Char('j')).unwrap();
        t.wait_until(|s| s.contains("Body of Rent") && header(s).as_deref() == Some("Conference"))
            .unwrap();
    }

    quit(t);
}
