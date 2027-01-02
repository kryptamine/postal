//! The colour a Label is given stays its own. See ADR 0050.

use crate::support;

use support::{
    fake_body::FakeBody,
    fake_imap::{FakeImap, FakeMessage, Outage},
    home::Home,
    log_says,
    picker::{label_rows, labeller},
    quit, wait_for,
};
use termlens::{Key, Screen, Terminal};

/// As many as leave one colour free.
const LABELS: [&str; 11] = [
    "Bills", "Codes", "Deals", "Forum", "Games", "House", "Music", "Notes", "Tests", "Trips",
    "Works",
];

fn gmail() -> FakeImap {
    let message = FakeMessage::new("Carol", "Newest", "2024-03-03T09:00:00Z");
    let server = FakeImap::start(vec![message.body(FakeBody::plain("Body of Newest"))]);
    for label in LABELS {
        server.add_folder(label, &[], Vec::new());
    }

    server.add_all_mail("[Gmail]/All Mail");
    server
}

fn postal(home: &Home) -> Terminal {
    let mut t = home
        .terminal()
        .size(140, 40)
        .env("POSTAL_LABEL_POLL", "1")
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();
    t
}

fn ready(server: &FakeImap, home: &Home) -> Terminal {
    let t = postal(home);
    wait_for(|| log_says(home, "read the Labels of every Message"));
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    t
}

/// Each Label in the popup with its dot's colour, by name; the selected row,
/// whose colours are its own, is read from a second look.
fn colours(t: &mut Terminal, count: usize) -> Vec<(String, String)> {
    t.send(Key::Char('t')).unwrap();
    let first = t.snapshot_after(|s| label_rows(s).len() == count).unwrap();
    t.send(Key::Down).unwrap();
    let before = dots(&first);
    let second = t.snapshot_after(|s| dots(s) != before).unwrap();
    t.send(Key::Esc).unwrap();
    t.wait_until(|s| labeller(s).is_empty()).unwrap();

    let mut colours = before;
    colours[0] = dots(&second).swap_remove(0);
    colours.sort();
    colours
}

fn dots(screen: &Screen) -> Vec<(String, String)> {
    let rows = (0..screen.rows()).filter_map(|y| {
        let row = screen.row_text(y);
        let (before, name) = row.split_once("] ● ")?;
        let column = u16::try_from(before.chars().count() + 2).unwrap();
        let name = name.split_whitespace().next()?.to_owned();
        let ink = screen.cell(y, column).unwrap().style().fg;
        Some((name, format!("{ink:?}")))
    });
    rows.collect()
}

fn create(t: &mut Terminal, name: &str) {
    t.send(Key::Char('t')).unwrap();
    t.wait_until(|s| !label_rows(s).is_empty()).unwrap();
    t.send_str(name).unwrap();
    t.wait_until(|s| label_rows(s) == [format!("+ Create \"{name}\"")])
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| labeller(s).is_empty()).unwrap();
}

fn wait_none(home: &Home, count: &str) {
    wait_for(|| {
        let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
        let left: i64 = cache.query_row(count, [], |row| row.get(0)).unwrap();
        left == 0
    });
}

fn without(colours: &[(String, String)], name: &str) -> Vec<(String, String)> {
    let kept = colours.iter().filter(|(of, _)| of != name);
    kept.cloned().collect()
}

// Made offline, then listed by the server and read by another run: `Aaa`
// sorts first, so colours dealt by name would all move.
#[test]
fn a_new_label_changes_no_colour() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    let old = colours(&mut t, LABELS.len());
    let mut inks: Vec<_> = old.iter().map(|(_, ink)| ink).collect();
    inks.sort();
    inks.dedup();
    assert_eq!(inks.len(), LABELS.len(), "{old:?}");

    server.fail(Outage::Offline);
    create(&mut t, "Zzz");
    create(&mut t, "Aaa");
    let offline = colours(&mut t, LABELS.len() + 2);
    assert_eq!(without(&without(&offline, "Zzz"), "Aaa"), old);
    quit(t);

    server.recover();
    let mut t = postal(&home);
    wait_for(|| server.lists("Aaa") && server.lists("Zzz"));
    wait_none(&home, "SELECT count(*) FROM label_change");
    assert_eq!(colours(&mut t, LABELS.len() + 2), offline);
    quit(t);
}

#[test]
fn a_label_deleted_changes_no_colour() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    let old = colours(&mut t, LABELS.len());
    quit(t);

    server.remove_folder("Bills");
    let mut t = postal(&home);
    wait_none(&home, "SELECT count(*) FROM mailbox WHERE name = 'Bills'");
    assert_eq!(colours(&mut t, LABELS.len() - 1), without(&old, "Bills"));
    quit(t);
}

// Two typed would promise one colour and get two.
#[test]
fn a_label_only_typed_has_no_colour_yet() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    let old = colours(&mut t, LABELS.len());
    t.send(Key::Char('t')).unwrap();
    t.wait_until(|s| !label_rows(s).is_empty()).unwrap();
    for name in ["Yyy", "Zzz"] {
        t.send_str(name).unwrap();
        t.wait_until(|s| label_rows(s) == [format!("+ Create \"{name}\"")])
            .unwrap();
        t.send(Key::Tab).unwrap();
        t.wait_until(|s| label_rows(s).len() > 1).unwrap();
    }

    // `Zzz` is the selected one, whose colours are its own.
    let screen = t.snapshot_after(|s| dots(s).len() > 1).unwrap();
    let typed = dots(&screen).into_iter().find(|(name, _)| name == "Yyy");
    let (_, typed) = typed.unwrap();
    assert!(old.iter().all(|(_, ink)| *ink != typed), "{screen}");
    quit(t);
}

// `Работа` and `работа/новый`.
#[test]
fn a_parent_in_another_case_shares_its_colour_in_any_script() {
    let server = gmail();
    for name in ["&BCAEMAQxBD4EQgQw-", "&BEAEMAQxBD4EQgQw-/&BD0EPgQyBEsEOQ-"] {
        server.add_folder(name, &[], Vec::new());
    }

    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    let colours = colours(&mut t, LABELS.len() + 2);
    let ink = |wanted: &str| colours.iter().find(|(name, _)| name == wanted).unwrap();
    assert_eq!(ink("Работа").1, ink("работа/новый").1);
    quit(t);
}

#[test]
fn a_new_label_takes_the_colour_a_deleted_one_left() {
    let server = gmail();
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home);
    let old = colours(&mut t, LABELS.len());
    quit(t);

    server.remove_folder("Bills");
    let mut t = postal(&home);
    wait_none(&home, "SELECT count(*) FROM mailbox WHERE name = 'Bills'");
    create(&mut t, "Zzz");
    let new = colours(&mut t, LABELS.len());
    let ink = |of: &[(String, String)], wanted: &str| {
        let found = of.iter().find(|(name, _)| name == wanted);
        found.unwrap().1.clone()
    };
    assert_eq!(ink(&new, "Zzz"), ink(&old, "Bills"));
    quit(t);

    // Nor does the next run find the colour still taken.
    wait_none(
        &home,
        "SELECT count(*) FROM label_hue WHERE family = 'Bills'",
    );
}
