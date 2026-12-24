//! Highlight: text of a mail marked with the mouse, and what of it reaches
//! the clipboard.

use crate::support;

use std::{fs, thread, time::Duration};

use support::{
    browser::Browser,
    editor::sending,
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage, Stall},
    fake_smtp::FakeSmtp,
    home::Home,
    picker::picked,
    quit,
    rendered::page,
    wait_for,
};
use termlens::{Key, MouseButton, Screen, Scroll, Terminal};

fn spawn_with(home: &Home, browser: &Browser, env: &[(&str, &str)]) -> Terminal {
    let builder = home.terminal().size(120, 30).env("PATH", browser.path());
    env.iter()
        .fold(builder, |builder, (name, value)| builder.env(name, value))
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

/// Postal on the one mail `body`, once `shown` is on screen.
fn open(body: FakeBody, shown: &str) -> (Terminal, FakeImap, Home, Browser) {
    let mail = FakeMessage::new("Ada", "Codes", "2024-11-18T09:00:00Z")
        .to("Me", "me@example.com")
        .body(body);
    let server = FakeImap::start(vec![mail]);
    let home = Home::for_server(&server);
    let browser = Browser::new();
    let mut t = spawn_with(&home, &browser, &[]);
    t.wait_until(|s| find(s, shown).is_some()).unwrap();
    (t, server, home, browser)
}

fn numbered(name: &str, count: usize) -> String {
    let lines: Vec<String> = (1..=count).map(|n| format!("{name} {n:02}")).collect();
    lines.join("\r\n")
}

/// The first column right of the Message List.
fn left(screen: &Screen) -> u16 {
    if screen.row_text(0).contains("Inbox") {
        42
    } else {
        0
    }
}

/// Where the first `needle` right of the Message List starts, as (column,
/// row).
fn find(screen: &Screen, needle: &str) -> Option<(u16, u16)> {
    let needle: Vec<char> = needle.chars().collect();
    (1..screen.rows()).find_map(|row| {
        let text: Vec<char> = screen.row_text(row).chars().collect();
        let col = (usize::from(left(screen))..text.len())
            .find(|&col| text[col..].starts_with(&needle))?;
        Some((u16::try_from(col).unwrap(), row))
    })
}

fn at(screen: &Screen, needle: &str) -> (u16, u16) {
    find(screen, needle).unwrap_or_else(|| panic!("no {needle:?} in\n{screen}"))
}

/// Presses on the first letter of `from` and releases on the last of `to`.
fn drag(t: &mut Terminal, from: &str, to: &str) {
    let (col, row) = at(&t.screen(), from);
    let (to_col, to_row) = at(&t.screen(), to);
    let last = to_col + u16::try_from(to.chars().count()).unwrap() - 1;
    t.drag(MouseButton::Left, col, row, last, to_row).unwrap();
}

fn copied(t: &mut Terminal, text: &str) {
    let done = t.wait_until(|s| s.clipboard().and_then(|c| c.text()) == Some(text));
    let screen = t.screen();
    let holds = screen.clipboard().and_then(|c| c.text());
    assert!(done.is_ok(), "{holds:?}, not {text:?}, from\n{screen}");
}

fn clipboard(screen: &Screen) -> &str {
    screen
        .clipboard()
        .and_then(|c| c.text())
        .unwrap_or_default()
}

/// The text shown reversed right of the Message List, rows joined by `|`.
fn highlighted(screen: &Screen) -> String {
    let rows = (0..screen.rows() - 1).map(|row| {
        (left(screen)..screen.cols())
            .filter_map(|col| screen.cell(row, col))
            .filter(|cell| cell.style().reverse)
            .map(|cell| match cell.contents() {
                "" if cell.is_wide_continuation() => "",
                "" => " ",
                text => text,
            })
            .collect::<String>()
    });
    rows.filter(|row| !row.is_empty())
        .collect::<Vec<_>>()
        .join("|")
}

fn clicks(t: &mut Terminal, times: usize, (col, row): (u16, u16)) {
    for _ in 0..times {
        t.click(col, row).unwrap();
    }
}

/// Longer than two clicks of a double click are apart.
fn rest() {
    thread::sleep(Duration::from_millis(500));
}

#[test]
fn a_drag_copies_what_it_highlights() {
    let body = FakeBody::plain("Your code is 482913.\r\n\r\n    let x = 1;\r\nThe end");
    let (mut t, _server, _home, _browser) = open(body, "The end");
    let (col, row) = at(&t.screen(), "482913");
    t.mouse_down(MouseButton::Left, col, row).unwrap();
    t.mouse_move(col + 5, row).unwrap();
    t.wait_until(|s| highlighted(s) == "482913").unwrap();
    // Nothing is copied before the release.
    assert!(t.screen().clipboard().is_none());
    t.mouse_up(MouseButton::Left, col + 5, row).unwrap();
    copied(&mut t, "482913");
    t.wait_until(|s| s.row_text(29).contains("Copied")).unwrap();
    assert_eq!(highlighted(&t.screen()), "482913");

    // The blank a row's part ends in is neither copied nor shown as if it were.
    let (col, row) = at(&t.screen(), "Your");
    t.drag(MouseButton::Left, col, row, col + 4, row).unwrap();
    copied(&mut t, "Your");
    t.wait_until(|s| highlighted(s) == "Your").unwrap();

    // Upwards too, a blank row kept, and the indentation of code.
    let (col, row) = at(&t.screen(), "The end");
    let (to_col, to_row) = at(&t.screen(), "code is");
    t.drag(MouseButton::Left, col + 2, row, to_col, to_row)
        .unwrap();
    copied(&mut t, "code is 482913.\n\n    let x = 1;\nThe");
    t.wait_until(|s| highlighted(s) == "code is 482913.|    let x = 1;|The")
        .unwrap();
    quit(t);
}

#[test]
fn a_highlight_goes_at_the_next_click_or_key() {
    let (mut t, _server, _home, _browser) = open(FakeBody::plain("Alpha beta"), "Alpha");
    let (col, row) = at(&t.screen(), "Alpha");
    drag(&mut t, "beta", "beta");
    t.wait_until(|s| highlighted(s) == "beta").unwrap();
    t.click(col, row + 3).unwrap();
    t.wait_until(|s| highlighted(s).is_empty()).unwrap();
    drag(&mut t, "Alpha", "Alpha");
    t.wait_until(|s| highlighted(s) == "Alpha").unwrap();
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| highlighted(s).is_empty()).unwrap();

    // A key ends a drag under way: its release copies nothing.
    t.mouse_down(MouseButton::Left, col, row).unwrap();
    t.mouse_move(col + 1, row).unwrap();
    t.wait_until(|s| highlighted(s) == "Al").unwrap();
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| highlighted(s).is_empty()).unwrap();
    t.mouse_move(col + 2, row).unwrap();
    t.mouse_up(MouseButton::Left, col + 2, row).unwrap();
    rest();
    copied(&mut t, "Alpha");
    assert_eq!(highlighted(&t.screen()), "");
    quit(t);
}

// The labels and the date are Postal's, not the mail's.
#[test]
fn the_header_highlights_without_its_labels() {
    let (mut t, _server, _home, _browser) = open(FakeBody::plain("Hello"), "Hello");
    let screen = t.screen();
    let from = at(&screen, "From    ");
    let value = |label: &str| {
        let (col, row) = at(&screen, label);
        let text: String = screen
            .row_text(row)
            .chars()
            .skip(usize::from(col) + 8)
            .collect();
        text.trim_end_matches([' ', '│']).to_owned()
    };
    let to = value("To      ");
    let sender = value("From    ");
    let sender = sender.split("  ").next().unwrap();
    let (col, row) = at(&screen, "Hello");
    t.drag(MouseButton::Left, from.0, from.1, col + 4, row)
        .unwrap();
    copied(&mut t, &format!("{sender}\n{to}\nCodes\n\nHello"));
    // From its address, a word ends at the bracket.
    let (col, row) = at(&t.screen(), "@");
    clicks(&mut t, 2, (col, row));
    let address = sender.split(['<', '>']).nth(1).unwrap().to_owned();
    copied(&mut t, &address);
    let subject = at(&t.screen(), "Codes");
    clicks(&mut t, 3, subject);
    copied(&mut t, "Codes");
    quit(t);
}

#[test]
fn borders_are_left_out() {
    let (mut t, _server, _home, _browser) = open(page("highlight_borders"), "Grey two");
    drag(&mut t, "Red one", "Grey two");
    t.wait_until(|s| s.clipboard().is_some()).unwrap();
    let screen = t.screen();
    let text = screen.clipboard().and_then(|c| c.text()).unwrap();
    let rows: Vec<Vec<&str>> = text
        .lines()
        .map(|line| line.split_whitespace().collect())
        .filter(|words: &Vec<_>| !words.is_empty())
        .collect();
    assert_eq!(
        rows,
        [
            vec!["Red", "one", "Red", "two"],
            vec!["Between", "them"],
            vec!["Grey", "one", "Grey", "two"]
        ]
    );
    assert!(text.lines().all(|line| line.trim_end() == line), "{text:?}");
    assert!(!highlighted(&screen).contains(['│', '─']), "{screen}");

    // Postal's own border starts no Highlight.
    let (_, row) = at(&screen, "Between");
    t.drag(MouseButton::Left, 119, row, 60, row).unwrap();
    t.wait_until(|s| highlighted(s).is_empty()).unwrap();
    quit(t);
}

#[test]
fn a_double_click_takes_a_word_and_a_triple_click_a_paragraph() {
    let body = FakeBody::plain(
        "Your code is 482913.\r\nOr \"ABC-123\", don't share (it)\r\n\r\nSecond part",
    );
    let (mut t, _server, _home, _browser) = open(body, "Second part");
    for (pointed, word) in [
        ("2913.", "482913"),
        ("C-123", "ABC-123"),
        ("n't", "don't"),
        ("it)", "it"),
        ("Your", "Your"),
    ] {
        rest();
        let place = at(&t.screen(), pointed);
        clicks(&mut t, 2, place);
        copied(&mut t, word);
        t.wait_until(|s| highlighted(s) == word).unwrap();
    }

    let place = at(&t.screen(), "share");
    clicks(&mut t, 3, place);
    copied(
        &mut t,
        "Your code is 482913.\nOr \"ABC-123\", don't share (it)",
    );
    // Slower, they are two clicks; a blank has no word.
    let place = at(&t.screen(), "Second");
    t.click(place.0, place.1).unwrap();
    rest();
    t.click(place.0, place.1).unwrap();
    rest();
    clicks(&mut t, 2, (place.0 + 6, place.1));
    rest();
    assert_eq!(highlighted(&t.screen()), "");
    let place = at(&t.screen(), "part");
    clicks(&mut t, 2, place);
    copied(&mut t, "part");
    quit(t);
}

const LONG: &str =
    "https://example.com/verify?token=0123456789abcdef0123456789abcdef0123456789abcdef0123456789";

// Wrapped at the pane, its rows are one word still; brackets and a closing
// full stop end a word but not a URL that holds them.
#[test]
fn a_word_is_the_whole_url() {
    let wiki = "https://example.com/a_(b)";
    let text = format!("Go to {LONG} now\r\n> {LONG}\r\nSee ({wiki}).");
    let (mut t, _server, _home, _browser) = open(FakeBody::plain(&text), "See (");
    for (pointed, url) in [
        ("verify", LONG),
        ("456789 now", LONG),
        ("a_(b", wiki),
        ("b))", wiki),
    ] {
        rest();
        let place = at(&t.screen(), pointed);
        clicks(&mut t, 2, place);
        copied(&mut t, url);
        // Something else on the clipboard before the next.
        rest();
        let place = at(&t.screen(), "See");
        clicks(&mut t, 2, place);
        copied(&mut t, "See");
    }

    let (col, row) = at(&t.screen(), "> https");
    clicks(&mut t, 2, (col + 4, row + 1));
    copied(&mut t, LONG);
    quit(t);
}

/// Everything of the mail from the first `from` to the last row of the pane.
fn copy_from(t: &mut Terminal, from: &str) {
    let (col, row) = at(&t.screen(), from);
    t.drag(MouseButton::Left, col, row, 118, 29).unwrap();
}

const PARAGRAPH: &str = "One paragraph goes on well past the edge of the pane it is shown in, \
                         and it is one line in the mail, however many rows it takes here.";

// Of the breaks only the mail's own are left, with what each took: a space,
// two of them, or nothing inside a word; a quote's prefix stands once.
#[test]
fn a_copy_of_plain_text_has_no_breaks_of_postals_own() {
    let wide = "The words of this one stop just where the pane does, two spaces after it";
    let mail = format!(
        "{PARAGRAPH}\n> {PARAGRAPH}\n> > short\n{LONG}\n\n    let x = 1;\n{wide}  there\nThe end"
    );
    let (mut t, _server, _home, _browser) =
        open(FakeBody::plain(&mail.replace('\n', "\r\n")), "The end");
    copy_from(&mut t, "One paragraph");
    copied(&mut t, &mail);
    // The prefix a row repeats is not highlighted: it is not copied.
    let shown = highlighted(&t.screen());
    assert_eq!(shown.matches('>').count(), 3, "{shown}");
    quit(t);
}

const HTML_COPY: &str = "\
First paragraph with a link that opens and words enough to go on past the edge of the pane it is in.

A line the mail breaks here,
and one more of its lines, long enough that the pane has to break it again somewhere.

• An item of a list that is long enough to wrap, and hang under its own first word.
• Short

let first = 1;
    let second = 2;

Last";

// A row that wrapped goes on after its indent, and a block, a break of the
// mail's and a line of code start anew.
#[test]
fn a_copy_of_html_has_no_breaks_of_postals_own() {
    let (mut t, _server, _home, _browser) = open(page("highlight_wraps"), "Last");
    copy_from(&mut t, "First paragraph");
    copied(&mut t, HTML_COPY);
    t.send(Key::Char('v')).unwrap();
    t.wait_until(|s| highlighted(s).is_empty() && find(s, "Last").is_some())
        .unwrap();
    copy_from(&mut t, "First paragraph");
    copied(&mut t, HTML_COPY);
    quit(t);
}

// A quote's prefix is Postal's, and stands once.
#[test]
fn a_quote_in_the_text_view_copies_its_prefix_once() {
    let (mut t, _server, _home, _browser) = open(page("highlight_quote"), "Last");
    t.send(Key::Char('v')).unwrap();
    t.wait_until(|s| find(s, "> One").is_some()).unwrap();
    copy_from(&mut t, "> One");
    copied(&mut t, &format!("> {PARAGRAPH}\n\nLast"));
    quit(t);
}

// Columns copy row by row as shown, though each wraps, and so do a float and
// the text beside it.
#[test]
fn a_copy_of_columns_goes_row_by_row() {
    let (mut t, _server, _home, _browser) = open(page("highlight_columns"), "Last");
    for (from, to) in [("Left", "wraps too"), ("Aside", "that wrap")] {
        let screen = t.screen();
        drag(&mut t, from, to);
        t.wait_until(|s| clipboard(s).starts_with(from) && clipboard(s).contains(to))
            .unwrap();
        let shown = at(&screen, to).1 - at(&screen, from).1 + 1;
        assert!(shown > 1, "{screen}");
        let after = t.screen();
        assert_eq!(clipboard(&after).lines().count(), usize::from(shown));
    }

    quit(t);
}

// A box in a line and a picture's name are words of it. Two boxes that touch
// are two words: they are not glued.
#[test]
fn a_box_in_a_line_is_a_word_of_it() {
    let (mut t, _server, _home, _browser) = open(page("highlight_boxes"), "Last");
    let boxed = at(&t.screen(), "Press");
    clicks(&mut t, 3, boxed);
    copied(
        &mut t,
        "Press Accept to say that you will be there, or let the sender know with a word of your own.",
    );
    rest();
    let named = at(&t.screen(), "shows where");
    clicks(&mut t, 3, named);
    t.wait_until(|s| {
        let text = clipboard(s);
        text.starts_with("Our ") && text.ends_with("the day you come.") && text.lines().count() == 1
    })
    .unwrap();
    rest();
    let second = at(&t.screen(), "Contact");
    assert!(second.1 > at(&t.screen(), "Products").1, "{}", t.screen());
    clicks(&mut t, 2, second);
    copied(&mut t, "Contact");
    quit(t);
}

const EVENT: &str = "BEGIN:VCALENDAR\r\nMETHOD:REQUEST\r\nBEGIN:VEVENT\r\nUID:wrap@example.com\r\n\
     DTSTART:20261203T140000Z\r\nSUMMARY:Planning\r\n\
     LOCATION:The large room on the second floor behind the kitchen\\, where the old printer stood\r\n\
     END:VEVENT\r\nEND:VCALENDAR\r\n";

#[test]
fn a_field_of_an_invitation_copies_as_one_line() {
    let body = FakeBody::multipart(
        "alternative",
        vec![
            FakeBody::plain("Last"),
            FakeBody::text("calendar", "7bit", EVENT),
        ],
    );
    let (mut t, _server, _home, _browser) = open(body, "Last");
    drag(&mut t, "The large", "stood");
    copied(
        &mut t,
        "The large room on the second floor behind the kitchen, where the old printer stood",
    );
    quit(t);
}

// The next word stands on a row of its own, and is no part of the URL.
#[test]
fn a_url_as_wide_as_the_pane_ends_there() {
    let (t, _server, _home, _browser) = open(FakeBody::plain("Hello"), "Hello");
    let screen = t.screen();
    let (col, _) = at(&screen, "Hello");
    let pane = usize::from(screen.cols() - 2 - col);
    quit(t);
    let url = format!("https://example.com/{}", "a".repeat(pane - 20));
    let body = FakeBody::plain(&format!("{url} next\r\n{url}\r\nlast"));
    let (mut t, _server, _home, _browser) = open(body, "last");
    let (col, row) = at(&t.screen(), "https");
    clicks(&mut t, 2, (col + 3, row));
    copied(&mut t, &url);
    assert!(!highlighted(&t.screen()).contains("next"));
    rest();
    let (col, row) = at(&t.screen(), "next");
    clicks(&mut t, 2, (col, row));
    copied(&mut t, "next");
    quit(t);
}

#[test]
fn a_word_of_a_link_is_its_url_only_where_it_shows() {
    let (mut t, _server, _home, _browser) = open(page("highlight_url"), "the help pages");
    let place = at(&t.screen(), "help pages");
    clicks(&mut t, 2, place);
    copied(&mut t, "help");
    let place = at(&t.screen(), "verify");
    clicks(&mut t, 2, place);
    copied(&mut t, LONG);
    quit(t);
}

// Rows of one link are one URL only when it wrapped there, and the blank
// after a URL is none of it.
#[test]
fn a_url_takes_no_more_than_itself() {
    let (mut t, _server, _home, _browser) = open(page("highlight_linked_urls"), "tracked");
    for (pointed, url) in [
        ("confirm", "https://example.com/confirm"),
        ("twice", "https://example.com/twice"),
        (
            "tracked",
            "https://example.com/tracked?token=0123456789abcdef0123456789abcdef0123456789abcdef0123456789",
        ),
    ] {
        rest();
        let place = at(&t.screen(), pointed);
        clicks(&mut t, 2, place);
        copied(&mut t, url);
    }

    rest();
    let (col, row) = at(&t.screen(), "twice");
    clicks(&mut t, 2, (col + 20, row));
    t.wait_until(|s| highlighted(s).is_empty()).unwrap();
    rest();
    assert_eq!(highlighted(&t.screen()), "");
    quit(t);
}

// The rows hidden between a header and what shows under it are not copied.
#[test]
fn a_drag_from_the_header_of_a_scrolled_mail_stays_in_it() {
    let body = FakeBody::plain(&numbered("Line", 60));
    let (mut t, _server, _home, _browser) = open(body, "Line 01");
    let (col, row) = at(&t.screen(), "Codes");
    for _ in 0..3 {
        t.scroll(col, 10, Scroll::Down).unwrap();
    }

    t.wait_until(|s| find(s, "Line 09").is_none()).unwrap();
    t.mouse_down(MouseButton::Left, col, row).unwrap();
    t.mouse_move(col + 3, row + 6).unwrap();
    t.mouse_move(col + 3, 29).unwrap();
    rest();
    assert!(find(&t.screen(), "Line 10").is_some(), "{}", t.screen());
    t.mouse_up(MouseButton::Left, col + 3, 29).unwrap();
    copied(&mut t, "Codes");
    quit(t);
}

// The wheel has nowhere to go in a mail shown whole.
#[test]
fn the_wheel_at_the_end_of_a_mail_leaves_a_drag_as_it_is() {
    let body = FakeBody::plain(&numbered("Line", 9));
    let (mut t, _server, _home, _browser) = open(body, "Line 09");
    let (col, row) = at(&t.screen(), "Line 03");
    t.mouse_down(MouseButton::Left, col, row).unwrap();
    t.mouse_move(col + 6, row).unwrap();
    t.scroll(col + 6, row, Scroll::Down).unwrap();
    t.mouse_up(MouseButton::Left, col + 6, row).unwrap();
    copied(&mut t, "Line 03");
    quit(t);
}

#[test]
fn a_drag_past_the_edge_scrolls_the_mail() {
    let body = FakeBody::plain(&numbered("Line", 60));
    let (mut t, _server, _home, _browser) = open(body, "Line 01");
    let (col, row) = at(&t.screen(), "Line 05");
    t.mouse_down(MouseButton::Left, col, row).unwrap();
    // The pointer rests on the hint line, and the mail goes on scrolling.
    t.mouse_move(col + 6, 29).unwrap();
    t.wait_until(|s| s.contains("Line 60")).unwrap();
    t.mouse_up(MouseButton::Left, col + 6, 29).unwrap();
    let all = numbered("Line", 60).replace("\r\n", "\n");
    copied(&mut t, all.split_once("Line 04\n").unwrap().1);

    // Back up over the header, which stays put over the body.
    let (col, row) = at(&t.screen(), "Line 58");
    t.mouse_down(MouseButton::Left, col + 6, row).unwrap();
    t.mouse_move(col, 1).unwrap();
    t.wait_until(|s| s.contains("Line 01") && highlighted(s).starts_with("Ada"))
        .unwrap();
    t.mouse_move(col, row - 20).unwrap();
    t.mouse_up(MouseButton::Left, col, row - 20).unwrap();
    t.wait_until(|s| {
        let text = s.clipboard().and_then(|c| c.text()).unwrap_or_default();
        text.starts_with("Line 0") && text.ends_with("Line 57\nLine 58")
    })
    .unwrap();
    quit(t);
}

// It is of the text and not of the screen: the wheel takes it along.
#[test]
fn a_highlight_scrolls_with_the_mail() {
    let body = FakeBody::plain(&numbered("Line", 60));
    let (mut t, _server, _home, _browser) = open(body, "Line 01");
    drag(&mut t, "Line 05", "Line 06");
    t.wait_until(|s| highlighted(s) == "Line 05|Line 06")
        .unwrap();
    let (col, row) = at(&t.screen(), "Line 07");
    t.scroll(col, row, Scroll::Down).unwrap();
    t.wait_until(|s| !s.contains("│ Line 03") && highlighted(s) == "Line 05|Line 06")
        .unwrap();
    // A drag goes on over what the wheel brings under it.
    let (col, row) = at(&t.screen(), "Line 10");
    t.mouse_down(MouseButton::Left, col, row).unwrap();
    t.mouse_move(col + 6, row).unwrap();
    t.scroll(col + 6, row, Scroll::Down).unwrap();
    t.mouse_up(MouseButton::Left, col + 6, row).unwrap();
    copied(&mut t, "Line 10\nLine 11\nLine 12\nLine 13");
    quit(t);
}

fn thread_mail() -> Vec<FakeMessage> {
    vec![
        FakeMessage::new("Ada", "Plans", "2024-11-17T09:00:00Z")
            .in_thread(0)
            .unread()
            .body(FakeBody::plain(&numbered("First", 40))),
        FakeMessage::new("Bob", "Re: Plans", "2024-11-18T09:00:00Z")
            .in_thread(0)
            .unread()
            .body(FakeBody::plain(&numbered("Second", 40))),
    ]
}

#[test]
fn in_reading_a_highlight_stays_in_its_message() {
    let server = FakeImap::start(thread_mail());
    let home = Home::for_server(&server);
    let browser = Browser::new();
    let mut t = spawn_with(&home, &browser, &[]);
    t.wait_until(|s| s.contains("Second 01")).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| !s.contains(" Inbox ") && s.contains("First 01"))
        .unwrap();
    for _ in 0..8 {
        t.scroll(5, 10, Scroll::Down).unwrap();
    }

    t.wait_until(|s| s.contains("First 40") && s.contains("Second 03"))
        .unwrap();
    // Past the Message's end it takes its last row whole, and no more scrolls.
    let (col, row) = at(&t.screen(), "First 38");
    t.drag(MouseButton::Left, col, row, col + 1, 29).unwrap();
    copied(&mut t, "First 38\nFirst 39\nFirst 40");
    assert!(t.screen().contains("First 38"), "{}", t.screen());
    // Past its start, it takes its header.
    let (col, row) = at(&t.screen(), "Second 02");
    t.mouse_down(MouseButton::Left, col + 8, row).unwrap();
    t.mouse_move(col, at(&t.screen(), "First 38").1).unwrap();
    t.wait_until(|s| highlighted(s).starts_with("Bob") && highlighted(s).ends_with("Second 02"))
        .unwrap();
    // Under its pinned header a Message scrolls back.
    t.mouse_up(MouseButton::Left, col, row - 1).unwrap();
    let (col, row) = at(&t.screen(), "First 38");
    t.mouse_down(MouseButton::Left, col + 7, row).unwrap();
    t.mouse_move(col, 1).unwrap();
    t.wait_until(|s| s.contains("First 01") && highlighted(s).starts_with("Ada"))
        .unwrap();
    t.mouse_up(MouseButton::Left, col, 1).unwrap();
    quit(t);
}

#[test]
fn a_drag_on_a_link_opens_nothing_and_copies() {
    let (mut t, _server, _home, browser) = open(page("mouse_links"), "a file");
    // Without the focus too.
    t.focus_out().unwrap();
    drag(&mut t, "the notes", "the notes");
    copied(&mut t, "the notes");
    // A second click takes the word, and opens the link no second time.
    t.focus_in().unwrap();
    rest();
    let place = at(&t.screen(), "agenda");
    clicks(&mut t, 2, place);
    copied(&mut t, "agenda");
    rest();
    assert_eq!(browser.opened(), ["https://example.com/agenda"]);
    quit(t);
}

#[test]
fn the_message_list_and_popups_highlight_nothing() {
    let (mut t, _server, _home, _browser) = open(FakeBody::plain("Hello"), "Hello");
    let (col, row) = at(&t.screen(), "Hello");
    t.drag(MouseButton::Left, 5, 2, 30, 4).unwrap();
    clicks(&mut t, 2, (5, 2));
    t.send(Key::Char('?')).unwrap();
    t.wait_until(|s| s.contains("/ to filter")).unwrap();
    t.drag(MouseButton::Left, col, row, col + 4, row).unwrap();
    t.send(Key::Esc).unwrap();
    t.wait_until(|s| !s.contains("/ to filter")).unwrap();
    t.send(Key::Char('f')).unwrap();
    t.wait_until(|s| !picked(s).is_empty()).unwrap();
    t.drag(MouseButton::Left, col, row, col + 4, row).unwrap();
    support::escape(&mut t, |s| s.contains("Hello") && picked(s).is_empty());
    assert!(t.screen().clipboard().is_none());
    // Nor does a drag over blank cells copy.
    t.drag(MouseButton::Left, col, row + 2, col + 4, row + 3)
        .unwrap();
    rest();
    assert!(t.screen().clipboard().is_none());
    drag(&mut t, "Hello", "Hello");
    copied(&mut t, "Hello");
    quit(t);
}

// herdr says itself that something was copied.
#[test]
fn herdr_gets_no_toast() {
    let mail =
        FakeMessage::new("Ada", "Codes", "2024-11-18T09:00:00Z").body(FakeBody::plain("Hello"));
    let server = FakeImap::start(vec![mail]);
    let home = Home::for_server(&server);
    let mut t = spawn_with(&home, &Browser::new(), &[("HERDR_ENV", "1")]);
    t.wait_until(|s| find(s, "Hello").is_some()).unwrap();
    drag(&mut t, "Hello", "Hello");
    copied(&mut t, "Hello");
    rest();
    assert!(!t.screen().contains("Copied"), "{}", t.screen());
    quit(t);
}

// New mail leaves a Highlight on its Message; it goes with the Message, and
// with the width its rows were wrapped to.
#[test]
fn a_highlight_lasts_as_long_as_its_message_shows() {
    let (mut t, server, _home, _browser) = open(FakeBody::plain("Hello"), "Hello");
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    drag(&mut t, "Hello", "Hello");
    t.wait_until(|s| highlighted(s) == "Hello").unwrap();
    server.deliver(
        FakeMessage::new("Eve", "Fresh", "2024-11-19T09:00:00Z").body(FakeBody::plain("Newer")),
    );
    t.wait_until(|s| s.contains(" 2/2 ") && highlighted(s) == "Hello")
        .unwrap();
    server.expunge(FIRST_UID);
    t.wait_until(|s| find(s, "Newer").is_some() && highlighted(s).is_empty())
        .unwrap();
    drag(&mut t, "Newer", "Newer");
    t.wait_until(|s| highlighted(s) == "Newer").unwrap();
    t.resize(110, 30).unwrap();
    t.wait_until(|s| s.contains("Newer") && highlighted(s).is_empty())
        .unwrap();
    quit(t);
}

#[test]
fn a_wide_glyph_is_highlighted_whole() {
    let (mut t, _server, _home, _browser) = open(FakeBody::plain("x 漢字 y"), "漢");
    let (col, row) = at(&t.screen(), "x ");
    t.drag(MouseButton::Left, col + 3, row, col + 4, row)
        .unwrap();
    copied(&mut t, "漢字");
    t.wait_until(|s| highlighted(s) == "漢字").unwrap();
    quit(t);
}

/// A mail `editor` wrote, once `waiting` says where it is.
fn write(home: &Home, editor: impl Fn(&str) -> String, waiting: &str) -> Terminal {
    let written = home.xdg_config_home().join("written");
    let long = "word ".repeat(30);
    let rows: Vec<String> = (1..=40).map(|n| format!("Row {n:02}")).collect();
    let text = format!(
        "To: bob@example.com\nSubject: Long {long}end\n\nSome {long}end\nsame part\n\n{LONG}{LONG}\n\n{}\n",
        rows.join("\n\n")
    );
    fs::write(&written, text).unwrap();
    let mut t = home
        .terminal()
        .size(100, 30)
        .env("EDITOR", editor(&format!("cp '{}'", written.display())))
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Hello")).unwrap();
    t.send(Key::Char('c')).unwrap();
    t.wait_until(|s| s.contains(waiting)).unwrap();
    t
}

fn open_local(t: &mut Terminal) {
    t.send(Key::Char('f')).unwrap();
    t.send_str("local").unwrap();
    t.wait_until(|s| picked(s).first().is_some_and(|f| f == "Local Drafts"))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains(" Local Drafts ") && s.contains("Long"))
        .unwrap();
    t.send(Key::Enter).unwrap();
}

fn hello() -> Vec<FakeMessage> {
    vec![FakeMessage::new("Ada", "Codes", "2024-11-18T09:00:00Z").body(FakeBody::plain("Hello"))]
}

#[test]
fn a_draft_highlights_its_header_and_body() {
    let server = FakeImap::start(hello());
    let home = Home::for_server(&server);
    let mut t = write(&home, str::to_owned, "Saved to Drafts");
    open_local(&mut t);
    t.wait_until(|s| s.contains(" Draft ") && s.contains("Row 01"))
        .unwrap();
    let recipient = at(&t.screen(), "bob@");
    clicks(&mut t, 2, recipient);
    copied(&mut t, "bob@example.com");
    // The header's label is left out, and a Subject over two rows is whole.
    let subject = at(&t.screen(), "Long");
    clicks(&mut t, 3, subject);
    copied(&mut t, &format!("Long {}end", "word ".repeat(30)));
    let (col, row) = at(&t.screen(), "To  ");
    t.drag(MouseButton::Left, col, row, col + 60, row).unwrap();
    copied(&mut t, "bob@example.com");
    // Past the bottom it scrolls to the Draft's end.
    let (col, row) = at(&t.screen(), "Row 01");
    t.mouse_down(MouseButton::Left, col, row).unwrap();
    t.mouse_move(col + 5, 29).unwrap();
    t.wait_until(|s| s.contains("Row 40")).unwrap();
    t.mouse_up(MouseButton::Left, col + 5, 29).unwrap();
    let rows: Vec<String> = (1..=40).map(|n| format!("Row {n:02}")).collect();
    copied(&mut t, &rows.join("\n\n"));
    quit(t);
}

// A Forward waits for its attachments, and a Send that its editor asked for
// and Postal refuses opens its Draft over another, with no key pressed.
#[test]
fn a_highlight_goes_when_another_draft_opens_over_its_own() {
    let body = FakeBody::multipart(
        "mixed",
        vec![
            FakeBody::plain("Hello"),
            FakeBody::file("application", "pdf").disposition_param("filename", "report.pdf"),
        ],
    );
    let mail = FakeMessage::new("Ada", "Codes", "2024-11-18T09:00:00Z").body(body);
    let server = FakeImap::start(vec![mail]);
    let home = Home::for_server(&server);
    let refused = home.xdg_config_home().join("refused");
    let editor = |write: &str| {
        let refused = refused.display();
        sending(&format!(
            "[ -e '{refused}' ] || {{ {write} \"$1\"; exit; }}; cp '{refused}'"
        ))
    };

    let mut t = write(&home, editor, "Saved to Drafts");
    fs::write(&refused, numbered("Refused", 30)).unwrap();
    server.stall(Stall::Part);
    t.send(Key::Char('F')).unwrap();
    t.wait_until(|s| s.contains("fetching the Message…"))
        .unwrap();
    open_local(&mut t);
    t.wait_until(|s| s.contains(" Draft ") && s.contains("Row 01"))
        .unwrap();
    drag(&mut t, "Row 01", "Row 01");
    t.wait_until(|s| highlighted(s) == "Row 01").unwrap();
    server.release();
    t.wait_until(|s| find(s, "Refused 20").is_some()).unwrap();
    assert_eq!(highlighted(&t.screen()), "");
    quit(t);
}

// Copied within the time a wait allows, however long a line; the tab, which
// the pane does not draw, is no break.
#[test]
fn a_long_line_of_a_draft_copies_as_one() {
    let long = "word ".repeat(4000);
    let server = FakeImap::start(hello());
    let home = Home::for_server(&server);
    let written = home.xdg_config_home().join("long");
    let text = format!("To: bob@example.com\nSubject: Long\n\nStart\t{long}end\n");
    fs::write(&written, text).unwrap();
    let mut t = home
        .terminal()
        .size(100, 30)
        .env("EDITOR", format!("cp '{}'", written.display()))
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Hello")).unwrap();
    t.send(Key::Char('c')).unwrap();
    t.wait_until(|s| s.contains("Saved to Drafts")).unwrap();
    open_local(&mut t);
    t.wait_until(|s| s.contains(" Draft ") && s.contains("Start"))
        .unwrap();
    let start = at(&t.screen(), "Start");
    clicks(&mut t, 3, start);
    copied(&mut t, &format!("Start{long}end"));
    quit(t);
}

// Shown as written, its long lines wrapped by the pane.
#[test]
fn an_outbox_message_highlights_too() {
    let (imap, smtp) = (FakeImap::start(hello()), FakeSmtp::start());
    smtp.down();
    let home = Home::for_servers(&imap, &smtp);
    let mut t = write(&home, sending, "1 outbox");
    open_local(&mut t);
    t.wait_until(|s| s.contains(" Outbox ") && s.contains("Row 01"))
        .unwrap();
    let place = at(&t.screen(), "same part");
    clicks(&mut t, 3, place);
    copied(
        &mut t,
        &format!("Some {}end\nsame part", "word ".repeat(30)),
    );
    let (col, row) = at(&t.screen(), "https");
    clicks(&mut t, 2, (col + 3, row + 1));
    copied(&mut t, &format!("{LONG}{LONG}"));
    quit(t);
}
