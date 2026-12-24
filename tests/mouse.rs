//! The mouse: when Postal has it and gives it back, and what the
//! wheel scrolls.

use crate::support;

use std::fs;

use support::{
    browser::Browser,
    editor::sending,
    escape,
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage},
    fake_smtp::FakeSmtp,
    home::Home,
    picker::picked,
    quit, wait_for,
};
use termlens::{Key, MouseMode, Screen, Scroll, Terminal};

/// Rows one notch of the wheel scrolls a mail.
const NOTCH: usize = 3;

fn spawn(home: &Home, browser: &Browser) -> Terminal {
    let mut t = home
        .terminal()
        .size(120, 30)
        .env("PATH", browser.path())
        .env(
            "PAGER",
            "cat > /dev/null; printf 'pager done'; read answer < /dev/tty",
        )
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains(" Inbox ")).unwrap();
    t
}

/// Sixty numbered lines, more than any pane here holds.
fn long_body() -> FakeBody {
    let lines: Vec<String> = (1..=60).map(|n| format!("Line {n:02}")).collect();
    FakeBody::plain(&lines.join("\r\n"))
}

fn start(messages: Vec<FakeMessage>) -> (FakeImap, Home, Browser) {
    let server = FakeImap::start(messages);
    let home = Home::for_server(&server);
    (server, home, Browser::new())
}

fn long_mail() -> Vec<FakeMessage> {
    vec![
        FakeMessage::new("Ada", "Older", "2024-11-17T09:00:00Z")
            .body(FakeBody::plain("Older body")),
        FakeMessage::new("Bob", "Newer", "2024-11-18T09:00:00Z").body(long_body()),
    ]
}

fn config(home: &Home) -> String {
    fs::read_to_string(home.config_path()).unwrap()
}

/// Presses, drags and the wheel, but never plain movement, which would draw
/// a frame for each cell the pointer crosses.
fn captured(screen: &Screen) -> bool {
    let modes = screen.mouse_modes();
    modes.contains(MouseMode::ButtonMotion) && !modes.contains(MouseMode::AnyMotion)
}

fn released(screen: &Screen) -> bool {
    screen.mouse_modes().is_empty()
}

// A program in the foreground and the shell after Postal get a terminal
// that reports no mouse: they would read a report as typed text.
#[test]
fn the_mouse_goes_with_the_terminal() {
    let (_server, home, browser) = start(long_mail());
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| s.contains("│ Line 01") && captured(s))
        .unwrap();

    t.send(Key::Char('|')).unwrap();
    t.wait_until(|s| s.contains("pager done") && released(s))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains(" Inbox ") && captured(s))
        .unwrap();

    t.send(Key::Char('q')).unwrap();
    assert!(t.wait_exit().unwrap().success());
    assert!(released(&t.screen()));
}

// Onboarding keeps the terminal's own paste and selection.
#[test]
fn onboarding_leaves_the_mouse_to_the_terminal() {
    let (_server, home, browser) = start(long_mail());
    let mut t = spawn(&home, &browser);
    t.wait_until(captured).unwrap();
    t.send(Key::Char(',')).unwrap();
    t.wait_until(|s| s.contains("+ Add account")).unwrap();
    t.send(Key::Down).unwrap();
    t.send(Key::Down).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("iCloud") && released(s))
        .unwrap();
    escape(&mut t, |s| s.contains(" Inbox ") && captured(s));
    quit(t);
}

#[test]
fn settings_gives_the_mouse_back_at_once() {
    let (_server, home, browser) = start(long_mail());
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| s.contains("│ Line 01") && captured(s))
        .unwrap();
    t.send(Key::Char(',')).unwrap();
    t.wait_until(|s| s.contains(" Settings ")).unwrap();
    for _ in 0..6 {
        t.send(Key::Tab).unwrap();
    }

    t.wait_until(|s| s.contains("Postal takes the mouse"))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(released).unwrap();
    wait_for(|| config(&home).contains("mouse = false"));
    escape(&mut t, |s| !s.contains(" Settings "));
    // The pager hands the terminal back as it was taken.
    t.send(Key::Char('|')).unwrap();
    t.wait_until(|s| s.contains("pager done")).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains(" Inbox ") && released(s))
        .unwrap();
    quit(t);

    let mut t = spawn(&home, &browser);
    t.wait_until(|s| s.contains("│ Line 01") && released(s))
        .unwrap();
    t.send(Key::Char(',')).unwrap();
    t.wait_until(|s| s.contains(" Settings ")).unwrap();
    for _ in 0..6 {
        t.send(Key::Tab).unwrap();
    }

    t.send(Key::Enter).unwrap();
    t.wait_until(captured).unwrap();
    // On is the default, which the file does not repeat.
    wait_for(|| !config(&home).contains("mouse"));
    quit(t);
}

/// Where the first `needle` under the top border starts, as (column, row), the
/// Message List beside it left out.
fn at(screen: &Screen, needle: &str) -> (u16, u16) {
    let list = screen.row_text(0).find("Inbox").map_or(0, |_| 42);
    let below = 1..screen.rows();
    let found = below.into_iter().find_map(|row| {
        let text: Vec<char> = screen.row_text(row).chars().collect();
        let needle: Vec<char> = needle.chars().collect();
        let col = (list..text.len()).find(|&col| text[col..].starts_with(&needle))?;
        Some((u16::try_from(col).unwrap(), row))
    });
    found.unwrap_or_else(|| panic!("no {needle:?} in\n{screen}"))
}

/// Whether the mail shows from `Line first` on.
fn from_line(screen: &Screen, first: usize) -> bool {
    screen.contains(&format!("│ Line {first:02}"))
        && !screen.contains(&format!("│ Line {:02}", first - 1))
}

#[test]
fn the_wheel_scrolls_the_preview_under_the_pointer() {
    let (_server, home, browser) = start(long_mail());
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| s.contains("│ Line 01")).unwrap();
    let (col, row) = at(&t.screen(), "Line 03");
    t.scroll(col + 4, row, Scroll::Down).unwrap();
    t.wait_until(|s| from_line(s, 1 + NOTCH)).unwrap();
    t.scroll(col + 4, row, Scroll::Down).unwrap();
    t.wait_until(|s| from_line(s, 1 + 2 * NOTCH)).unwrap();
    t.scroll(col + 4, row, Scroll::Up).unwrap();
    t.wait_until(|s| from_line(s, 1 + NOTCH)).unwrap();
    assert!(t.screen().contains(" 1/2 "), "{}", t.screen());

    // The hint line is no pane.
    t.scroll(col + 4, 29, Scroll::Up).unwrap();
    t.scroll(col + 4, row, Scroll::Down).unwrap();
    t.wait_until(|s| from_line(s, 1 + 2 * NOTCH)).unwrap();
    quit(t);
}

#[test]
fn the_wheel_scrolls_reading() {
    let (_server, home, browser) = start(long_mail());
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| s.contains("│ Line 01")).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| !s.contains(" Inbox ") && s.contains("Line 01"))
        .unwrap();
    // The From, To and blank rows go first, then stay pinned over the body.
    for _ in 0..4 {
        t.scroll(5, 10, Scroll::Down).unwrap();
    }

    t.wait_until(|s| s.contains("From    Bob") && !s.contains("Line 12") && s.contains("Line 13"))
        .unwrap();
    quit(t);
}

#[test]
fn the_wheel_works_without_the_focus() {
    let (_server, home, browser) = start(long_mail());
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| s.contains("│ Line 01")).unwrap();
    t.focus_out().unwrap();
    let (col, row) = at(&t.screen(), "Line 03");
    t.scroll(col + 4, row, Scroll::Down).unwrap();
    t.wait_until(|s| from_line(s, 1 + NOTCH)).unwrap();
    quit(t);
}

/// Message 1 is the oldest.
fn many(count: i64) -> Vec<FakeMessage> {
    (1..=count)
        .map(|n| {
            let date = chrono::DateTime::UNIX_EPOCH + chrono::Duration::hours(n);
            let body = FakeBody::plain(&format!("Body of message {n}"));
            FakeMessage::new("Sender", &format!("Message {n:04}"), &date.to_rfc3339()).body(body)
        })
        .collect()
}

/// Whether the list shows the card of Message `n`; the Preview's Subject is
/// right of it.
fn card(screen: &Screen, n: i64) -> bool {
    let subject = format!("Message {n:04}");
    (0..screen.rows()).any(|row| {
        screen
            .row_text(row)
            .chars()
            .take(42)
            .collect::<String>()
            .contains(&subject)
    })
}

fn preview(screen: &Screen, place: &str, n: i64) -> bool {
    screen.row_text(0).contains(&format!(" {place} "))
        && screen.contains(&format!("Body of message {n} "))
}

fn scroll_list(t: &mut Terminal, notches: usize, wheel: Scroll) {
    for _ in 0..notches {
        t.scroll(5, 10, wheel).unwrap();
    }
}

// Far from the selection, past every card read around it, the list shows
// its cards and the Preview its Message.
#[test]
fn the_wheel_moves_the_list_and_not_the_selection() {
    let (_server, home, browser) = start(many(200));
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| preview(s, "1/200", 200) && card(s, 200))
        .unwrap();
    scroll_list(&mut t, 100, Scroll::Down);
    t.wait_until(|s| card(s, 100) && !card(s, 101) && preview(s, "1/200", 200))
        .unwrap();

    // Past the end the last card stays at the bottom.
    scroll_list(&mut t, 150, Scroll::Down);
    t.wait_until(|s| card(s, 1) && card(s, 5) && preview(s, "1/200", 200))
        .unwrap();
    scroll_list(&mut t, 1, Scroll::Up);
    t.wait_until(|s| !card(s, 1) && card(s, 5)).unwrap();

    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| card(s, 199) && !card(s, 5) && preview(s, "2/200", 199))
        .unwrap();
    quit(t);
}

// Mail that comes, and mail deleted elsewhere, the selected one too, leave
// the list where the wheel put it.
#[test]
fn a_scrolled_list_stays_while_mail_comes_and_goes() {
    let (server, home, browser) = start(many(200));
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| preview(s, "1/200", 200)).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    scroll_list(&mut t, 100, Scroll::Down);
    let held = |s: &Screen| card(s, 100) && !card(s, 101);
    t.wait_until(held).unwrap();
    server.deliver(FakeMessage::new("Eve", "Fresh", "2024-11-18T09:00:00Z"));
    t.wait_until(|s| preview(s, "2/201", 200) && held(s))
        .unwrap();
    let newest = FIRST_UID + 199;
    server.expunge(newest);
    t.wait_until(|s| preview(s, "2/200", 199) && held(s))
        .unwrap();

    scroll_list(&mut t, 150, Scroll::Down);
    t.wait_until(|s| card(s, 1)).unwrap();
    server.expunge_range(FIRST_UID..=FIRST_UID + 99);
    t.wait_until(|s| preview(s, "2/100", 199) && card(s, 101) && card(s, 105))
        .unwrap();
    quit(t);
}

// The wheel has nothing to move in a list that fits, and so takes no hold
// of it: the selection stays in sight as mail comes in above.
#[test]
fn the_wheel_does_not_hold_a_list_that_fits() {
    let (server, home, browser) = start(many(3));
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| preview(s, "1/3", 3)).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    scroll_list(&mut t, 2, Scroll::Down);
    for n in 4..=20 {
        let date = format!("2024-11-18T09:{n:02}:00Z");
        server.deliver(FakeMessage::new("Eve", &format!("Message {n:04}"), &date));
    }

    t.wait_until(|s| preview(s, "18/20", 3) && card(s, 3))
        .unwrap();
    quit(t);
}

#[test]
fn the_wheel_scrolls_what_a_search_found() {
    let (_server, home, browser) = start(many(200));
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| preview(s, "1/200", 200)).unwrap();
    t.send(Key::Char('/')).unwrap();
    t.send_str("message").unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.row_text(29).contains("/message ") && card(s, 200))
        .unwrap();
    scroll_list(&mut t, 250, Scroll::Down);
    t.wait_until(|s| card(s, 1) && preview(s, "1/200", 200))
        .unwrap();
    quit(t);
}

#[test]
fn the_wheel_near_the_end_starts_a_backfill() {
    let (_server, home, browser) = start(many(700));
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| preview(s, "1/500", 700)).unwrap();
    scroll_list(&mut t, 480, Scroll::Down);
    t.wait_until(|s| preview(s, "1/700", 700)).unwrap();
    quit(t);
}

/// Local Drafts' one row opened, a mail of sixty paragraphs `editor` wrote.
fn open_written(home: &Home, editor: impl Fn(&str) -> String, waiting: &str) -> Terminal {
    let written = home.xdg_config_home().join("written");
    let lines: Vec<String> = (1..=60).map(|n| format!("Row {n:02}")).collect();
    let text = format!(
        "To: bob@example.com\nSubject: Long\n\n{}\n",
        lines.join("\n\n")
    );
    fs::write(&written, text).unwrap();
    let mut t = home
        .terminal()
        .size(100, 30)
        .env("EDITOR", editor(&format!("cp '{}'", written.display())))
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Line 01")).unwrap();
    t.send(Key::Char('c')).unwrap();
    t.wait_until(|s| s.contains(waiting)).unwrap();
    t.send(Key::Char('f')).unwrap();
    t.send_str("local").unwrap();
    t.wait_until(|s| picked(s).first().is_some_and(|f| f == "Local Drafts"))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains(" Local Drafts ") && s.contains("Long"))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t
}

/// Past the last row and stopped there, so a notch back moves it.
fn scrolls_to_its_end(t: &mut Terminal) {
    for _ in 0..80 {
        t.scroll(20, 10, Scroll::Down).unwrap();
    }

    t.wait_until(|s| s.row_text(27).contains("Row 60")).unwrap();
    t.scroll(20, 10, Scroll::Up).unwrap();
    t.wait_until(|s| !s.contains("Row 60") && s.contains("Row 58"))
        .unwrap();
}

#[test]
fn the_wheel_scrolls_a_draft() {
    let (_server, home, _browser) = start(long_mail());
    let mut t = open_written(&home, str::to_owned, "Saved to Drafts");
    t.wait_until(|s| s.contains(" Draft ") && s.contains("Row 01"))
        .unwrap();
    scrolls_to_its_end(&mut t);
    quit(t);
}

#[test]
fn the_wheel_scrolls_an_outbox_message() {
    let (imap, smtp) = (FakeImap::start(long_mail()), FakeSmtp::start());
    smtp.down();
    let home = Home::for_servers(&imap, &smtp);
    let mut t = open_written(&home, sending, "1 outbox");
    t.wait_until(|s| s.contains(" Outbox ") && s.contains("Row 01"))
        .unwrap();
    scrolls_to_its_end(&mut t);
    quit(t);
}
