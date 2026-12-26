//! What a click does to the rows it lands on: in the Message List, a Search,
//! Reading, Local Drafts and the popups.

use crate::support;

use std::{fs, thread, time::Duration};

use support::{
    card::selected_subject,
    fake_body::FakeBody,
    fake_imap::{FakeImap, FakeMessage, Outage},
    highlight::{clipboard, rest},
    home::Home,
    picker::{mover, picked, picker, show},
    quit,
    screen::{hint_line, list},
    wait_for,
};
use termlens::{Key, MouseButton, Screen, Scroll, Terminal};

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

// Only the left button alone clicks, and only where it was pressed.
#[test]
fn a_press_that_is_no_click_selects_nothing() {
    let (_server, _home, mut t) = started(mail(5));
    t.wait_until(|s| selected(s, "Subject 05", "Body 05"))
        .unwrap();
    let [third, fourth] = ["Subject 03", "Subject 04"].map(|n| card(&t.screen(), n));
    t.click_with(MouseButton::Left.ctrl(), COLUMN, third)
        .unwrap();
    // No motion comes between, as when a terminal drops it.
    t.mouse_down(MouseButton::Left, COLUMN, third).unwrap();
    t.mouse_up(MouseButton::Left, COLUMN, fourth).unwrap();
    rest();
    assert!(
        selected(&t.screen(), "Subject 05", "Body 05"),
        "{}",
        t.screen()
    );

    // Some terminals report a move within the cell pressed.
    t.mouse_down(MouseButton::Left, COLUMN, fourth).unwrap();
    t.mouse_move(COLUMN, fourth).unwrap();
    t.mouse_up(MouseButton::Left, COLUMN, fourth).unwrap();
    t.wait_until(|s| selected(s, "Subject 04", "Body 04"))
        .unwrap();
    quit(t);
}

// The wheel put another card under the pointer: the second press is not on
// what the first selected.
#[test]
fn a_click_after_the_wheel_is_no_double_click() {
    let (_server, _home, mut t) = started(mail(20));
    t.wait_until(|s| selected(s, "Subject 20", "Body 20"))
        .unwrap();
    let row = card(&t.screen(), "Subject 18");
    t.click(COLUMN, row).unwrap();
    t.scroll(COLUMN, row, Scroll::Down).unwrap();
    t.click(COLUMN, row).unwrap();
    t.wait_until(|s| selected(s, "Subject 17", "Body 17"))
        .unwrap();
    quit(t);
}

// Twenty columns are the least the list is drawn in.
#[test]
fn the_narrowest_list_takes_a_click() {
    let server = FakeImap::start(mail(3));
    let home = Home::for_server(&server);
    let mut t = home
        .terminal()
        .size(20, 24)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    let screen = t.snapshot_after(|s| s.contains("Body 03")).unwrap();
    let row = row_with(&screen, "Subject 02");
    t.click(10, row).unwrap();
    t.wait_until(|s| selected_subject(s).as_deref() == Some("Subject 02"))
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
    t.wait_until(|s| selected(s, "Subject 000", "Body 000") && list(s).contains("Body 800"))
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
    // Past the focusing, but within a double click: the first to count. A
    // Postal slow to read the focus takes it for part of the focusing.
    wait_for(|| {
        thread::sleep(Duration::from_millis(200));
        t.click(COLUMN, row).unwrap();
        let shown = |s: &Screen| selected(s, "Subject 03", "Body 03");
        t.wait_until_for(shown, Duration::from_secs(3)).is_ok()
    });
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

fn reply(sender: &'static str, body: &str, day: u32) -> FakeMessage {
    let date = format!("2024-03-{day:02}T09:00:00Z");
    FakeMessage::new(sender, "Plans", &date)
        .body(FakeBody::plain(body))
        .in_thread(0)
}

// The second press of a double click lands on what the first unfolded: it
// neither folds it again nor copies a word of it.
#[test]
fn a_click_in_reading_unfolds_what_is_folded() {
    let (_server, _home, mut t) = started(vec![
        reply("Ada", "Ada asks", 1),
        reply("Bob", "Bob answers", 2),
        reply("Cid", "Cid agrees", 3),
        reply("Dee", "Dee settles it", 4),
    ]);
    t.wait_until(|s| s.contains("Dee settles it")).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| reading(s, "2 earlier messages")).unwrap();
    // The blank row between two Messages is neither.
    let row = row_with(&t.screen(), "2 earlier messages");
    t.click(6, row + 1).unwrap();
    t.click(6, row).unwrap();
    t.wait_until(|s| !s.contains("earlier messages") && s.contains("│▎Bob"))
        .unwrap();

    let row = row_with(&t.screen(), "Cid agrees");
    t.click(6, row).unwrap();
    t.click(6, row).unwrap();
    t.wait_until(|s| s.contains("│▎From    Cid")).unwrap();
    rest();
    // An unfolded Message stays so under a click.
    t.click(6, row).unwrap();
    let row = row_with(&t.screen(), "Ada asks");
    t.click(6, row).unwrap();
    t.wait_until(|s| s.contains("│▎From    Ada") && s.contains("From    Cid"))
        .unwrap();
    assert_eq!(clipboard(&t.screen()), "");
    quit(t);
}

/// Where `text` starts on the screen, as (column, row).
fn place(screen: &Screen, text: &str) -> (u16, u16) {
    let row = row_with(screen, text);
    let line = screen.row_text(row);
    let before = line.split(text).next().unwrap().chars().count();
    (u16::try_from(before).unwrap(), row)
}

fn click_on(t: &mut Terminal, text: &str) {
    let (col, row) = place(&t.screen(), text);
    t.click(col, row).unwrap();
}

/// Fifty more Folders than the Inbox, each of one Message.
fn labelled() -> (FakeImap, Home, Terminal) {
    let server = FakeImap::start(mail(2));
    for n in 0..50 {
        let date = "2024-01-01T09:00:00Z";
        let held = FakeMessage::new("Eve", &format!("Held {n:02}"), date);
        server.add_folder(&format!("Label {n:02}"), &[], vec![held]);
    }

    let home = Home::for_server(&server);
    let mut t = spawn(&home);
    t.wait_until(|s| s.contains("Body 02")).unwrap();
    (server, home, t)
}

#[test]
fn the_folder_picker_is_scrolled_and_clicked() {
    let (_server, _home, mut t) = labelled();
    t.send(Key::Char('f')).unwrap();
    t.wait_until(|s| picked(s).iter().any(|row| row.starts_with("Label 00")))
        .unwrap();
    let (col, row) = place(&t.screen(), "Label 01");
    // Beside the popup the wheel scrolls nothing.
    t.scroll(1, row, Scroll::Up).unwrap();
    for _ in 0..4 {
        t.scroll(col, row, Scroll::Down).unwrap();
    }

    // Under the Inbox and Local Drafts, twelve rows down.
    t.wait_until(|s| {
        picked(s)
            .first()
            .is_some_and(|row| row.starts_with("Label 10"))
    })
    .unwrap();
    // The Query, the rule and the border are no Folders.
    let (border, query_row) = place(&t.screen(), "│ > ");
    let query_col = border + 2;
    t.click(query_col, query_row).unwrap();
    t.click(query_col, query_row + 1).unwrap();
    t.click(border, row).unwrap();
    click_on(&mut t, "Label 13");
    t.wait_until(|s| picker(s).is_empty() && s.contains(" Label 13 ") && s.contains("Held 13"))
        .unwrap();

    t.send(Key::Char('f')).unwrap();
    t.wait_until(|s| !picker(s).is_empty()).unwrap();
    // A key brings the selection back into sight.
    let selected = |s: &Screen| picked(s).iter().any(|row| row.starts_with("Label 13"));
    t.wait_until(selected).unwrap();
    for _ in 0..30 {
        t.scroll(col, row, Scroll::Down).unwrap();
    }

    t.wait_until(|s| picked(s).iter().any(|row| row.starts_with("Label 49")))
        .unwrap();
    assert!(!selected(&t.screen()), "{}", t.screen());
    t.send(Key::Up).unwrap();
    t.wait_until(|s| picked(s).iter().any(|row| row.starts_with("Label 12")))
        .unwrap();
    // The hint line is outside too.
    t.click(3, 23).unwrap();
    t.wait_until(|s| picker(s).is_empty() && s.contains(" Label 13 "))
        .unwrap();
    quit(t);
}

// A click there would move mail: it only selects, for `Enter` to move.
#[test]
fn a_click_on_a_folder_to_move_to_moves_nothing() {
    let (server, _home, mut t) = labelled();
    t.send(Key::Char('m')).unwrap();
    t.wait_until(|s| mover(s).iter().any(|row| row.starts_with("Label 04")))
        .unwrap();
    let (col, row) = place(&t.screen(), "Label 04");
    t.click(col, row).unwrap();
    t.click(col, row).unwrap();
    t.wait_until(|s| s.cell(row, col).is_some_and(|c| c.style().reverse))
        .unwrap();
    assert!(!mover(&t.screen()).is_empty(), "{}", t.screen());
    assert_eq!(server.subjects("INBOX"), ["Subject 01", "Subject 02"]);
    t.send(Key::Enter).unwrap();
    wait_for(|| server.subjects("Label 04") == ["Held 04", "Subject 02"]);
    quit(t);
}

// A row is highlighted from border to border, and takes a click as far.
#[test]
fn a_folder_takes_a_click_from_border_to_border() {
    let (_server, _home, mut t) = labelled();
    t.send(Key::Char('m')).unwrap();
    let screen = t
        .snapshot_after(|s| mover(s).iter().any(|row| row.starts_with("Label 05")))
        .unwrap();
    let (left, top) = place(&screen, "┌ Move to");
    let title: Vec<char> = screen.row_text(top).chars().collect();
    let width = title[usize::from(left)..].iter().position(|&c| c == '┐');
    let right = left + u16::try_from(width.unwrap()).unwrap();
    for (col, label) in [(left + 1, "Label 04"), (right - 1, "Label 05")] {
        let (text, row) = place(&t.screen(), label);
        t.click(col, row).unwrap();
        t.wait_until(|s| s.cell(row, text).is_some_and(|c| c.style().reverse))
            .unwrap();
    }

    quit(t);
}

// The Folder pressed on is gone by the release: the one selected is not
// shown in its place.
#[test]
fn a_click_on_a_folder_gone_meanwhile_shows_none() {
    let (server, _home, mut t) = labelled();
    t.send(Key::Char('f')).unwrap();
    let labelled = |s: &Screen| picked(s).iter().any(|row| row.starts_with("Label 01"));
    let screen = t.snapshot_after(labelled).unwrap();
    let (col, row) = place(&screen, "Label 01");
    t.mouse_down(MouseButton::Left, col, row).unwrap();
    server.remove_folder("Label 01");
    server.fail(Outage::Offline);
    server.recover();
    t.wait_until(|s| !picked(s).is_empty() && !labelled(s))
        .unwrap();
    t.mouse_up(MouseButton::Left, col, row).unwrap();
    rest();
    assert!(!picker(&t.screen()).is_empty(), "{}", t.screen());
    quit(t);
}

fn config(home: &Home) -> String {
    fs::read_to_string(home.config_path()).unwrap()
}

fn sign_ins(server: &FakeImap) -> usize {
    let commands = server.commands().into_iter();
    commands.filter(|c| c.starts_with("AUTHENTICATE")).count()
}

fn settings(t: &mut Terminal) {
    t.wait_until(|s| s.contains("Body 02")).unwrap();
    t.send(Key::Char(',')).unwrap();
    // Settled: a click on a frame half drawn finds no tab.
    t.snapshot_after(|s| s.contains(" Settings ") && s.contains("esc close"))
        .unwrap();
}

#[test]
fn settings_shows_the_tab_clicked_and_takes_its_row() {
    let (_server, home, mut t) = started(mail(2));
    settings(&mut t);
    click_on(&mut t, "Notify");
    t.snapshot_after(|s| s.contains("raises a desktop notification"))
        .unwrap();
    // Between two tabs there is none.
    let (col, row) = place(&t.screen(), " Icons ");
    t.click(col + 7, row).unwrap();
    click_on(&mut t, "never");
    wait_for(|| config(&home).contains("notify = \"never\""));
    quit(t);
}

// The Accounts read the Name at start, so closing Settings opens them anew.
#[test]
fn a_click_edits_a_setting_and_one_outside_closes_settings() {
    let (server, home, mut t) = started(mail(2));
    settings(&mut t);
    click_on(&mut t, "Name");
    t.snapshot_after(|s| s.contains("in the From line"))
        .unwrap();
    click_on(&mut t, "none");
    t.wait_until(|s| s.contains("type the Name")).unwrap();
    t.send_str("Zoe").unwrap();
    t.snapshot_after(|s| s.contains(" Zoe ")).unwrap();
    // What is typed stays under a click on its own row.
    rest();
    click_on(&mut t, " Zoe ");
    t.send(Key::Enter).unwrap();
    wait_for(|| config(&home).contains("name = \"Zoe\""));

    // One for each of the Account's two connections.
    wait_for(|| sign_ins(&server) == 2);
    t.click(1, 1).unwrap();
    t.wait_until(|s| !s.contains(" Settings ") && s.contains("Body 02"))
        .unwrap();
    wait_for(|| sign_ins(&server) > 2);
    quit(t);
}

// Two rows of the tab fit, and the wheel shows the third.
#[test]
fn the_wheel_scrolls_settings() {
    let server = FakeImap::start(mail(2));
    let home = Home::for_server(&server);
    let mut t = home
        .terminal()
        .size(120, 17)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    settings(&mut t);
    click_on(&mut t, "Notify");
    let screen = t.snapshot_after(|s| s.contains("always")).unwrap();
    assert!(!screen.contains("never"), "{screen}");
    let (col, row) = place(&screen, "always");
    t.scroll(col, row, Scroll::Down).unwrap();
    t.wait_until(|s| s.contains("never")).unwrap();
    quit(t);
}

// While Settings asks whether to unlink, a click is any key but `y`.
#[test]
fn a_click_does_not_unlink_an_account() {
    let (_server, home, mut t) = started(mail(2));
    let before = config(&home);
    settings(&mut t);
    for target in ["  Signature", " Icons "] {
        t.send(Key::Char('d')).unwrap();
        t.wait_until(|s| s.contains("Unlink ")).unwrap();
        click_on(&mut t, target);
        t.wait_until(|s| !s.contains("Unlink ") && s.contains("+ Add account"))
            .unwrap();
    }

    // The Account's own row is only selected: `Enter` does nothing there.
    t.send(Key::Down).unwrap();
    t.wait_until(|s| s.contains(" edit ")).unwrap();
    click_on(&mut t, "@");
    t.wait_until(|s| !s.contains(" edit ")).unwrap();
    assert_eq!(config(&home), before);
    quit(t);
}

#[test]
fn the_help_is_scrolled_and_closed_with_the_mouse() {
    let (_server, _home, mut t) = started(mail(2));
    t.wait_until(|s| s.contains("Body 02")).unwrap();
    t.send(Key::Char('?')).unwrap();
    t.wait_until(|s| s.contains(" Help ") && s.contains("next / previous"))
        .unwrap();
    let first = t.screen().row_text(4);
    // Beside the popup the wheel scrolls nothing.
    t.scroll(0, 10, Scroll::Down).unwrap();
    t.scroll(60, 10, Scroll::Down).unwrap();
    t.scroll(60, 10, Scroll::Down).unwrap();
    t.scroll(60, 10, Scroll::Up).unwrap();
    t.wait_until(|s| s.row_text(4) != first).unwrap();
    t.scroll(60, 10, Scroll::Up).unwrap();
    t.wait_until(|s| s.row_text(4) == first).unwrap();
    // Inside it a click does nothing.
    t.click(60, 10).unwrap();
    t.scroll(60, 10, Scroll::Down).unwrap();
    t.wait_until(|s| s.contains(" Help ") && s.row_text(4) != first)
        .unwrap();
    // The card under the click that closes it is not selected, by the
    // second press of a double click either.
    let row = 9;
    t.click(2, row).unwrap();
    t.click(2, row).unwrap();
    t.wait_until(|s| !s.contains(" Help ") && s.contains("Body 02"))
        .unwrap();
    assert!(selected(&t.screen(), "Subject 02", "Body 02"));
    quit(t);
}
