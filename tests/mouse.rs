//! The mouse: when Postal has it and gives it back, what the wheel scrolls,
//! and what a click opens.

use crate::support;

use std::{fs, thread, time::Duration};

use support::{
    browser::Browser,
    editor::sending,
    escape,
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage, Stall},
    fake_smtp::FakeSmtp,
    home::Home,
    picker::picked,
    quit,
    rendered::page,
    wait_for,
};
use termlens::{Key, MouseButton, MouseMode, Screen, Scroll, Terminal};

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

    t.wait_until(|s| s.contains("Postal takes the mouse") && s.contains("enter turn off"))
        .unwrap();
    let switch = |s: &Screen| {
        let mut rows = (0..s.rows()).map(|row| s.row_text(row));
        rows.find(|row| row.contains("Postal takes the mouse"))
            .is_some_and(|row| row.split_whitespace().any(|word| word == "on"))
    };
    assert!(switch(&t.screen()), "{}", t.screen());
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| released(s) && !switch(s) && s.contains("enter turn on"))
        .unwrap();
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

const NOTES: &str = "https://example.com/notes";
const AGENDA: &str = "https://example.com/agenda";

fn linked_mail() -> FakeMessage {
    FakeMessage::new("Ada", "Links", "2024-11-18T09:00:00Z").body(page("mouse_links"))
}

// The agenda opened last says that nothing before it opened anything.
#[test]
fn a_click_on_a_link_opens_it() {
    let (_server, home, browser) = start(vec![linked_mail()]);
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| s.contains("a file")).unwrap();
    let (col, row) = at(&t.screen(), "the notes");
    t.click(col + 8, row).unwrap();
    browser.wait_for(&[NOTES]);

    // Beside a link, and on one that must not leave Postal.
    t.click(col - 2, row).unwrap();
    t.click(col + 9, row).unwrap();
    let (file_col, file_row) = at(&t.screen(), "a file");
    t.click(file_col, file_row).unwrap();
    // A drag, one that comes back where it began too, and other buttons.
    t.drag(MouseButton::Left, col, row, col + 4, row).unwrap();
    t.mouse_down(MouseButton::Left, col, row).unwrap();
    t.mouse_move(col + 1, row).unwrap();
    t.mouse_move(col, row).unwrap();
    t.mouse_up(MouseButton::Left, col, row).unwrap();
    t.click_with(MouseButton::Right, col, row).unwrap();
    t.click_with(MouseButton::Left.ctrl(), col, row).unwrap();

    let (col, row) = at(&t.screen(), "the agenda");
    t.click(col, row).unwrap();
    browser.wait_for(&[NOTES, AGENDA]);
    quit(t);
}

#[test]
fn a_click_in_hint_mode_only_ends_it() {
    let (_server, home, browser) = start(vec![linked_mail()]);
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| s.contains("a file")).unwrap();
    let (col, row) = at(&t.screen(), "the agenda");
    let plain = t.screen().row_text(row);
    t.send(Key::Char('o')).unwrap();
    t.wait_until(|s| s.row_text(row) != plain).unwrap();
    t.click(col + 4, row).unwrap();
    t.wait_until(|s| s.row_text(row) == plain).unwrap();
    assert_eq!(browser.opened(), Vec::<String>::new());
    t.click(col + 4, row).unwrap();
    browser.wait_for(&[AGENDA]);
    quit(t);
}

// A terminal may report the click that focuses it before the focus or
// after, and herdr passes that click on.
#[test]
fn the_click_that_focuses_postal_opens_nothing() {
    let (_server, home, browser) = start(vec![linked_mail()]);
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| s.contains("a file")).unwrap();
    let (notes_col, row) = at(&t.screen(), "the notes");
    let (agenda_col, agenda_row) = at(&t.screen(), "the agenda");
    // Before the terminal has reported any focus.
    t.mouse_down(MouseButton::Left, notes_col, row).unwrap();
    t.focus_in().unwrap();
    t.mouse_up(MouseButton::Left, notes_col, row).unwrap();
    t.focus_out().unwrap();
    t.click(notes_col, row).unwrap();
    t.focus_in().unwrap();
    t.click(notes_col, row).unwrap();
    // Longer than a focusing click takes to follow the focus.
    thread::sleep(Duration::from_millis(400));
    // The focus gone before the release.
    t.mouse_down(MouseButton::Left, notes_col, row).unwrap();
    t.focus_out().unwrap();
    t.mouse_up(MouseButton::Left, notes_col, row).unwrap();
    t.focus_in().unwrap();
    thread::sleep(Duration::from_millis(400));
    t.click(agenda_col, agenda_row).unwrap();
    browser.wait_for(&[AGENDA]);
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

// In Reading a header stays pinned over the body scrolled under it: a click
// lands on what shows, not on the line below.
#[test]
fn a_click_in_reading_opens_what_shows_there() {
    let mail = FakeMessage::new("Ada", "Many links", "2024-11-18T09:00:00Z")
        .body(page("mouse_many_links"));
    let (_server, home, browser) = start(vec![mail]);
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| s.contains("link 01")).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| !s.contains(" Inbox ") && s.contains("link 01"))
        .unwrap();
    for _ in 0..5 {
        t.scroll(5, 10, Scroll::Down).unwrap();
    }

    t.wait_until(|s| s.contains("From    Ada") && !s.contains("link 13"))
        .unwrap();
    // The rows of the pinned header cover links.
    t.click(4, 1).unwrap();
    t.click(4, 3).unwrap();
    let (col, row) = at(&t.screen(), "link 20");
    t.click(col, row).unwrap();
    browser.wait_for(&["https://example.com/20"]);
    quit(t);
}

#[test]
fn a_click_on_an_attachment_opens_it() {
    let files = FakeBody::multipart(
        "mixed",
        vec![
            FakeBody::plain("See the files."),
            FakeBody::file("application", "pdf")
                .lines(10)
                .disposition_param("filename", "report.pdf"),
            FakeBody::file("text", "csv")
                .lines(10)
                .disposition_param("filename", "rates.csv"),
        ],
    );
    let mail = FakeMessage::new("Ada", "Files", "2024-11-18T09:00:00Z").body(files);
    let (_server, home, browser) = start(vec![mail]);
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| s.contains("See the files.") && s.contains("rates.csv"))
        .unwrap();
    // The separator before it is no attachment.
    let (col, row) = at(&t.screen(), "rates.csv");
    t.click(col - 2, row).unwrap();
    t.click(col, row).unwrap();
    wait_for(|| browser.opened().len() == 1);
    assert!(
        browser.opened()[0].ends_with("rates.csv"),
        "{:?}",
        browser.opened()
    );

    t.send(Key::Enter).unwrap();
    t.wait_until(|s| !s.contains(" Inbox ") && s.contains("report.pdf"))
        .unwrap();
    let (col, row) = at(&t.screen(), "report.pdf");
    t.click(col, row).unwrap();
    wait_for(|| browser.opened().len() == 2);
    assert!(
        browser.opened()[1].ends_with("report.pdf"),
        "{:?}",
        browser.opened()
    );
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

// From one end to the other, past every card read around the selection.
#[test]
fn a_jump_across_the_list_shows_its_cards() {
    let (server, home, browser) = start(many(200));
    // Each batch of bodies indexed has the list read its cards anew.
    server.stall(Stall::Index);
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| preview(s, "1/200", 200)).unwrap();
    wait_for(|| server.commands().iter().any(|c| c.contains("<0.32768>")));
    t.send(Key::Char('G')).unwrap();
    t.wait_until(|s| preview(s, "200/200", 1) && card(s, 1) && card(s, 5))
        .unwrap();
    t.send(Key::Char('g')).unwrap();
    t.wait_until(|s| preview(s, "1/200", 200) && card(s, 200) && card(s, 196))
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

// Back at its top the list shows new mail as it comes, wheel or not.
#[test]
fn a_list_scrolled_back_to_its_top_shows_new_mail() {
    let (server, home, browser) = start(many(200));
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| preview(s, "1/200", 200)).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    scroll_list(&mut t, 20, Scroll::Down);
    t.wait_until(|s| !card(s, 200)).unwrap();
    scroll_list(&mut t, 20, Scroll::Up);
    t.wait_until(|s| card(s, 200)).unwrap();
    server.deliver(FakeMessage::new(
        "Eve",
        "Message 0201",
        "2024-11-18T09:00:00Z",
    ));
    t.wait_until(|s| preview(s, "2/201", 200) && card(s, 201))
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

// Once mail deleted elsewhere leaves few enough cards to fit, the list is
// the selection's again, and new mail above moves it along.
#[test]
fn a_scrolled_list_that_comes_to_fit_follows_the_selection() {
    let (server, home, browser) = start(many(20));
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| preview(s, "1/20", 20)).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    t.send(Key::Char('G')).unwrap();
    t.wait_until(|s| preview(s, "20/20", 1) && card(s, 1) && !card(s, 20))
        .unwrap();
    scroll_list(&mut t, 20, Scroll::Up);
    t.wait_until(|s| card(s, 20) && !card(s, 1)).unwrap();
    server.expunge_range(FIRST_UID + 3..=FIRST_UID + 19);
    t.wait_until(|s| preview(s, "3/3", 1) && card(s, 1))
        .unwrap();
    for n in 4..=20 {
        let date = format!("2024-11-18T09:{n:02}:00Z");
        server.deliver(FakeMessage::new("Eve", &format!("Message {n:04}"), &date));
    }

    t.wait_until(|s| preview(s, "20/20", 1) && card(s, 1))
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

// A page is asked for near the end alone, however many cards the wheel passed.
#[test]
fn the_wheel_far_from_the_end_asks_for_no_older_page() {
    let (server, home, browser) = start(many(700));
    // The Folder pass walks it alone, so only a page brings the Inbox more.
    server.add_folder("[Gmail]/All Mail", &["\\All"], Vec::new());
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| preview(s, "1/500", 700)).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    scroll_list(&mut t, 100, Scroll::Down);
    t.wait_until(|s| card(s, 600) && !card(s, 601)).unwrap();
    // Once every row there is comes, none is left to ask for.
    thread::sleep(Duration::from_millis(500));
    let screen = t.screen();
    assert!(preview(&screen, "1/500", 700), "{screen}");
    quit(t);
}

// A key that takes the selected Thread away brings the list back to it.
#[test]
fn a_delete_brings_a_scrolled_list_back_to_the_selection() {
    let (server, home, browser) = start(many(200));
    server.add_folder("Trash", &["\\Trash"], Vec::new());
    let mut t = spawn(&home, &browser);
    t.wait_until(|s| preview(s, "1/200", 200)).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    scroll_list(&mut t, 100, Scroll::Down);
    t.wait_until(|s| card(s, 100) && !card(s, 101)).unwrap();
    t.send(Key::Backspace).unwrap();
    t.wait_until(|s| preview(s, "1/199", 199) && card(s, 199) && !card(s, 100))
        .unwrap();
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
