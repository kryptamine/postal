//! What a click does to the rows it lands on: in the Message List, a Search,
//! Reading, Local Drafts and the popups.

use crate::support;

use std::{fs, thread, time::Duration};

use support::{
    card::selected_subject,
    fake_body::FakeBody,
    fake_imap::{FakeImap, FakeMessage},
    highlight::{clipboard, rest},
    home::Home,
    picker::show,
    quit,
    screen::{hint_line, list},
    wait_for,
};
use termlens::{Key, Screen, Scroll, Terminal};

/// A column inside the Message List, off the marks and the avatars.
const COLUMN: u16 = 15;

/// Each body fills the screen, so a click in Reading is on its text.
fn mail(count: u32) -> Vec<FakeMessage> {
    (1..=count)
        .map(|n| {
            let date = format!("2024-03-{n:02}T09:00:00Z");
            FakeMessage::new("Ada", &format!("Subject {n:02}"), &date).body(FakeBody::plain(
                &format!("Body {n:02} is long\r\n").repeat(30),
            ))
        })
        .collect()
}

/// At 120 columns the Preview is beside the Message List.
fn spawn(home: &Home) -> Terminal {
    let mut t = home
        .terminal()
        .size(120, 24)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains(" Inbox ")).unwrap();
    t
}

fn started(messages: Vec<FakeMessage>) -> (FakeImap, Home, Terminal) {
    let server = FakeImap::start(messages);
    let home = Home::for_server(&server);
    let t = spawn(&home);
    (server, home, t)
}

/// The row of the list's card with this subject; the Preview has it too.
fn card(screen: &Screen, subject: &str) -> u16 {
    let row = list(screen).lines().position(|row| row.contains(subject));
    u16::try_from(row.unwrap_or_else(|| panic!("no {subject}: {screen}"))).unwrap()
}

fn selected(screen: &Screen, subject: &str, body: &str) -> bool {
    selected_subject(screen).as_deref() == Some(subject) && screen.contains(body)
}

fn reading(screen: &Screen, body: &str) -> bool {
    !screen.contains(" Inbox ") && screen.contains(body)
}

#[test]
fn a_click_selects_the_thread_and_a_double_click_reads_it() {
    let (_server, _home, mut t) = started(mail(5));
    t.wait_until(|s| selected(s, "Subject 05", "Body 05"))
        .unwrap();
    let row = card(&t.screen(), "Subject 03");
    // Any row of the card is the card.
    t.click(COLUMN, row + 1).unwrap();
    t.wait_until(|s| selected(s, "Subject 03", "Body 03"))
        .unwrap();

    let row = card(&t.screen(), "Subject 04");
    t.click(COLUMN, row).unwrap();
    t.click(COLUMN, row).unwrap();
    t.wait_until(|s| reading(s, "Body 04")).unwrap();
    quit(t);
}

// Selecting a card cut short at the bottom scrolls it into sight, so the
// second press lands on another card.
#[test]
fn a_double_click_reads_the_thread_its_first_click_selected() {
    let (_server, _home, mut t) = started(mail(20));
    t.wait_until(|s| selected(s, "Subject 20", "Body 20"))
        .unwrap();
    let screen = t.screen();
    let last = (1..=20)
        .find(|n| list(&screen).contains(&format!("Subject {n:02}")))
        .unwrap();
    let row = card(&screen, &format!("Subject {last:02}"));
    assert!(row > 19, "{screen}");
    t.click(COLUMN, row).unwrap();
    t.click(COLUMN, row).unwrap();
    t.wait_until(|s| reading(s, &format!("Body {last:02}")))
        .unwrap();
    // A third click highlights nothing of the mail that opened there.
    t.click(COLUMN, row).unwrap();
    t.send(Key::Char('q')).unwrap();
    t.wait_until(|s| s.contains(" Inbox ")).unwrap();
    assert_eq!(clipboard(&t.screen()), "");
    quit(t);
}

#[test]
fn a_click_beside_the_cards_selects_nothing() {
    let (_server, _home, mut t) = started(mail(5));
    t.wait_until(|s| selected(s, "Subject 05", "Body 05"))
        .unwrap();
    let row = card(&t.screen(), "Subject 03");
    // The border, then the blank rows under the last card.
    t.click(0, row).unwrap();
    t.click(COLUMN, 0).unwrap();
    t.click(COLUMN, 20).unwrap();
    t.click(COLUMN, 20).unwrap();
    // Pressed on a card and released on another.
    t.drag(termlens::MouseButton::Left, COLUMN, row, COLUMN, row + 3)
        .unwrap();
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| selected(s, "Subject 04", "Body 04"))
        .unwrap();
    quit(t);
}

#[test]
fn a_click_under_a_date_group_selects_the_card_drawn_there() {
    let now = chrono::Utc::now();
    let messages = [0, 40, 400, 800].map(|days| {
        let date = (now - chrono::Duration::days(days))
            .format("%Y-%m-%dT%H:%M:%SZ")
            .to_string();
        FakeMessage::new("Ada", &format!("Subject {days:03}"), &date)
            .body(FakeBody::plain(&format!("Body {days:03}")))
    });
    let (_server, _home, mut t) = started(messages.into());
    t.wait_until(|s| selected(s, "Subject 000", "Body 000"))
        .unwrap();
    // The first row of the last card is under three rules.
    let row = card(&t.screen(), "Subject 800");
    t.click(COLUMN, row - 1).unwrap();
    t.wait_until(|s| selected(s, "Subject 800", "Body 800"))
        .unwrap();
    // The rule over it is no card.
    t.click(COLUMN, row - 2).unwrap();
    rest();
    let row = card(&t.screen(), "Subject 040");
    t.click(COLUMN, row).unwrap();
    t.wait_until(|s| selected(s, "Subject 040", "Body 040"))
        .unwrap();
    quit(t);
}

#[test]
fn a_click_drops_the_picks() {
    let (_server, _home, mut t) = started(mail(5));
    t.wait_until(|s| selected(s, "Subject 05", "Body 05"))
        .unwrap();
    t.send(Key::Char('J')).unwrap();
    t.wait_until(|s| hint_line(s).contains("2 picked")).unwrap();
    let row = card(&t.screen(), "Subject 02");
    t.click(COLUMN, row).unwrap();
    t.wait_until(|s| selected(s, "Subject 02", "Body 02") && !hint_line(s).contains("picked"))
        .unwrap();
    quit(t);
}

#[test]
fn the_click_that_focuses_postal_selects_nothing() {
    let (_server, _home, mut t) = started(mail(5));
    t.wait_until(|s| selected(s, "Subject 05", "Body 05"))
        .unwrap();
    let row = card(&t.screen(), "Subject 03");
    t.focus_out().unwrap();
    t.click(COLUMN, row).unwrap();
    t.focus_in().unwrap();
    // Past the focusing, but within a double click: the first to count.
    thread::sleep(Duration::from_millis(200));
    t.click(COLUMN, row).unwrap();
    t.wait_until(|s| selected(s, "Subject 03", "Body 03"))
        .unwrap();
    assert!(t.screen().contains(" Inbox "), "{}", t.screen());
    quit(t);
}

// The Query is typed on after a click, as after an arrow key.
#[test]
fn a_click_selects_a_match_while_the_query_is_typed() {
    let (_server, _home, mut t) = started(mail(5));
    t.wait_until(|s| selected(s, "Subject 05", "Body 05"))
        .unwrap();
    t.send(Key::Char('/')).unwrap();
    t.send_str("subj").unwrap();
    t.wait_until(|s| hint_line(s).contains("/subj") && list(s).contains("Subject 02"))
        .unwrap();
    let row = card(&t.screen(), "Subject 02");
    t.click(COLUMN, row).unwrap();
    t.wait_until(|s| selected(s, "Subject 02", "Body 02"))
        .unwrap();
    t.send_str("ect").unwrap();
    t.wait_until(|s| hint_line(s).contains("/subject")).unwrap();
    rest();
    let row = card(&t.screen(), "Subject 04");
    t.click(COLUMN, row).unwrap();
    t.click(COLUMN, row).unwrap();
    t.wait_until(|s| reading(s, "Body 04")).unwrap();
    t.send(Key::Char('q')).unwrap();
    t.wait_until(|s| selected(s, "Subject 04", "Body 04") && hint_line(s).contains("/subject"))
        .unwrap();
    quit(t);
}

#[test]
fn a_double_click_on_the_count_of_trash_lists_its_matches() {
    let server = FakeImap::start(mail(2));
    let old = FakeMessage::new("Ada", "Subject 99", "2023-10-01T09:00:00Z");
    server.add_folder("Trash", &["\\Trash"], vec![old]);
    let home = Home::for_server(&server);
    let mut t = spawn(&home);
    t.wait_until(|s| selected(s, "Subject 02", "Body 02"))
        .unwrap();
    t.send(Key::Char('/')).unwrap();
    t.send_str("subject").unwrap();
    t.wait_until(|s| list(s).contains("1 more in Trash"))
        .unwrap();
    t.send(Key::Enter).unwrap();
    let row = card(&t.screen(), "1 more in Trash");
    t.click(COLUMN, row).unwrap();
    t.wait_until(|s| s.contains("enter lists them")).unwrap();
    t.click(COLUMN, row).unwrap();
    t.wait_until(|s| list(s).contains("Subject 99") && !list(s).contains("Subject 02"))
        .unwrap();
    quit(t);
}

/// `count` Drafts on disk, the last the newest.
fn drafts(home: &Home, count: u32) {
    fs::create_dir_all(home.drafts_dir()).unwrap();
    for n in 1..=count {
        let text = format!("To: bob@example.com\nSubject: Draft {n:02}\n\nText {n:02}\n");
        fs::write(home.drafts_dir().join(format!("{n:02}.eml")), text).unwrap();
    }
}

fn row_with(screen: &Screen, text: &str) -> u16 {
    let row = (0..screen.rows()).find(|&row| screen.row_text(row).contains(text));
    row.unwrap_or_else(|| panic!("no {text}: {screen}"))
}

fn draft_selected(screen: &Screen, subject: &str) -> bool {
    let rows = 1..screen.rows() - 1;
    let mut chosen = rows.filter(|&row| screen.cell(row, 1).is_some_and(|c| c.style().reverse));
    chosen
        .next()
        .is_some_and(|row| screen.row_text(row).contains(subject))
}

// The wheel moves the rows and not the selection, and a click under it
// takes the row that shows there, which stays where it is.
#[test]
fn local_drafts_are_scrolled_selected_and_opened_with_the_mouse() {
    let server = FakeImap::start(mail(1));
    let home = Home::for_server(&server);
    drafts(&home, 40);
    let mut t = spawn(&home);
    t.wait_until(|s| s.contains("Body 01")).unwrap();
    show(&mut t, "local");
    t.wait_until(|s| draft_selected(s, "Draft 40")).unwrap();
    t.scroll(30, 10, Scroll::Down).unwrap();
    t.wait_until(|s| s.row_text(1).contains("Draft 37"))
        .unwrap();
    let row = row_with(&t.screen(), "Draft 30");
    t.click(30, row).unwrap();
    t.wait_until(|s| draft_selected(s, "Draft 30")).unwrap();
    assert!(t.screen().row_text(1).contains("Draft 37"));
    // On the border there is no row.
    t.click(0, 5).unwrap();
    t.click(30, 0).unwrap();
    rest();
    let row = row_with(&t.screen(), "Draft 33");
    t.click(30, row).unwrap();
    t.click(30, row).unwrap();
    t.wait_until(|s| s.contains(" Draft ") && s.contains("Text 33"))
        .unwrap();
    rest();
    // The rows under an open Draft take no click.
    t.click(30, row + 1).unwrap();
    t.send(Key::Char('q')).unwrap();
    t.wait_until(|s| draft_selected(s, "Draft 33")).unwrap();
    wait_for(|| fs::read_dir(home.drafts_dir()).unwrap().count() == 40);
    quit(t);
}
