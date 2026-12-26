//! Highlight: text of a mail marked with the mouse, and what of it reaches
//! the clipboard.

use crate::support;

use std::{
    fs,
    time::{Duration, Instant},
};

use support::{
    browser::Browser,
    editor::sending,
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage, Stall},
    fake_smtp::FakeSmtp,
    highlight::{
        LONG, at, clicks, copied, drag, find, hello, highlighted, open, open_local, rest,
        spawn_with, write,
    },
    home::Home,
    picker::picked,
    quit,
    rendered::page,
    wait_for,
};
use termlens::{Key, MouseButton, Scroll, Terminal};

fn numbered(name: &str, count: usize) -> String {
    let lines: Vec<String> = (1..=count).map(|n| format!("{name} {n:02}")).collect();
    lines.join("\r\n")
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
    // A field of several words is one paragraph.
    let value = at(&t.screen(), &to);
    clicks(&mut t, 3, value);
    copied(&mut t, &to);
    quit(t);
}

// The blank row under the header has none of the attachments over it.
#[test]
fn a_drag_over_the_header_takes_the_attachments_once() {
    let body = FakeBody::multipart(
        "mixed",
        vec![
            FakeBody::plain("Hello"),
            FakeBody::file("application", "pdf"),
        ],
    );
    let (mut t, _server, _home, _browser) = open(body, "Hello");
    drag(&mut t, "Codes", "Hello");
    t.wait_until(|s| s.clipboard().is_some()).unwrap();
    let screen = t.screen();
    let text = screen.clipboard().and_then(|c| c.text()).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 4, "{text:?}");
    assert_eq!((lines[0], lines[2], lines[3]), ("Codes", "", "Hello"));
    assert!(!lines[1].is_empty(), "{text:?}");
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
        "Your code is 482913.\r\nOr \"ABC-123\", don't share (it)\r\n\r\nSecond 'quoted' part",
    );
    let (mut t, _server, _home, _browser) = open(body, "Second");
    for (pointed, word) in [
        ("2913.", "482913"),
        ("C-123", "ABC-123"),
        ("n't", "don't"),
        ("uoted", "quoted"),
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

// A row every 50 ms, whatever else wakes the screen: some 35 rows hidden
// take no less than this.
#[test]
fn a_drag_past_the_edge_scrolls_at_a_pace_to_read_by() {
    let body = FakeBody::plain(&numbered("Line", 60));
    let (mut t, _server, _home, _browser) = open(body, "Line 01");
    let (col, row) = at(&t.screen(), "Line 05");
    t.mouse_down(MouseButton::Left, col, row).unwrap();
    let start = Instant::now();
    t.mouse_move(col + 6, 29).unwrap();
    t.wait_until(|s| s.contains("Line 60")).unwrap();
    assert!(
        start.elapsed() > Duration::from_millis(1500),
        "{:?}",
        start.elapsed()
    );
    t.mouse_up(MouseButton::Left, col + 6, 29).unwrap();
    quit(t);
}

// Its row under the header is the mail's edge while the mail is scrolled.
#[test]
fn a_drag_held_on_the_header_scrolls_back_and_on_the_row_under_it_does_not() {
    let body = FakeBody::plain(&numbered("Line", 60));
    let (mut t, _server, _home, _browser) = open(body, "Line 01");
    let (col, first) = at(&t.screen(), "Line 01");
    for _ in 0..5 {
        t.scroll(col, 10, Scroll::Down).unwrap();
    }

    t.wait_until(|s| find(s, "Line 16").is_some_and(|(_, row)| row == first))
        .unwrap();
    let (_, row) = at(&t.screen(), "Line 20");
    t.mouse_down(MouseButton::Left, col, row).unwrap();
    t.mouse_move(col, first).unwrap();
    t.wait_until(|s| highlighted(s).starts_with("Line 16"))
        .unwrap();
    rest();
    assert_eq!(at(&t.screen(), "Line 16").1, first, "{}", t.screen());
    t.mouse_move(col, first - 1).unwrap();
    t.wait_until(|s| find(s, "Line 01").is_some()).unwrap();
    t.mouse_up(MouseButton::Left, col, first).unwrap();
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
    // Before the pointer moves or lets go.
    t.wait_until(|s| highlighted(s) == "Line 10|Line 11|Line 12|Line 13")
        .unwrap();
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

/// Reading `thread_mail`, on the first row of its first Message.
fn reading(server: &FakeImap, home: &Home) -> Terminal {
    let mut t = spawn_with(home, &Browser::new(), &[]);
    t.wait_until(|s| s.contains("Second 01")).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| !s.contains(" Inbox ") && s.contains("First 01"))
        .unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    t
}

// `new` beside the date is Postal's, as the date is.
#[test]
fn in_reading_the_new_mark_is_no_part_of_the_sender() {
    let server = FakeImap::start(thread_mail());
    let home = Home::for_server(&server);
    let mut t = reading(&server, &home);
    let joins = FakeMessage::new("Eve", "Re: Plans", "2024-11-19T09:00:00Z")
        .in_thread(0)
        .unread()
        .body(FakeBody::plain("Eve has news"));
    server.deliver(joins);
    t.wait_until(|s| s.contains(" 1/3 ")).unwrap();
    for _ in 0..40 {
        t.scroll(5, 10, Scroll::Down).unwrap();
    }

    let screen = t.snapshot_after(|s| s.contains("Eve has news")).unwrap();
    let (col, row) = at(&screen, "From    Eve");
    let from = screen.row_text(row);
    assert!(from.contains(" new "), "{screen}");
    let sender = from.split("From    ").nth(1).unwrap();
    let sender = sender.split("  ").next().unwrap().to_owned();
    clicks(&mut t, 3, (col + 8, row));
    copied(&mut t, &sender);
    quit(t);
}

// Held past an edge of the pane, a drag scrolls no further than its Message
// goes, whatever the stack holds there.
#[test]
fn in_reading_a_drag_scrolls_to_the_ends_of_its_message_alone() {
    let server = FakeImap::start(thread_mail());
    let home = Home::for_server(&server);
    let mut t = reading(&server, &home);
    let (col, row) = at(&t.screen(), "First 05");
    t.mouse_down(MouseButton::Left, col, row).unwrap();
    t.mouse_move(col + 1, 29).unwrap();
    t.wait_until(|s| find(s, "First 40").is_some()).unwrap();
    rest();
    // The pane's last row, over its border and the hint line.
    assert_eq!(at(&t.screen(), "First 40").1, 27, "{}", t.screen());
    t.mouse_up(MouseButton::Left, col + 1, 29).unwrap();

    for _ in 0..4 {
        t.scroll(5, 10, Scroll::Down).unwrap();
    }

    t.wait_until(|s| find(s, "First 40").is_some_and(|(_, row)| row == 15))
        .unwrap();
    let (_, row) = at(&t.screen(), "Second 02");
    t.mouse_down(MouseButton::Left, col, row).unwrap();
    t.mouse_move(col, 0).unwrap();
    t.wait_until(|s| highlighted(s).starts_with("Bob")).unwrap();
    rest();
    assert_eq!(at(&t.screen(), "First 40").1, 15, "{}", t.screen());
    t.mouse_up(MouseButton::Left, col, 0).unwrap();
    quit(t);
}

// The wheel took the Message out over the pane: the drag has all of it from
// where it started, not what stands before.
#[test]
fn in_reading_a_drag_whose_message_scrolled_out_takes_its_end() {
    let server = FakeImap::start(thread_mail());
    let home = Home::for_server(&server);
    let mut t = reading(&server, &home);
    for _ in 0..8 {
        t.scroll(5, 10, Scroll::Down).unwrap();
    }

    t.wait_until(|s| find(s, "First 40").is_some() && find(s, "Second 03").is_some())
        .unwrap();
    let (col, row) = at(&t.screen(), "First 38");
    t.mouse_down(MouseButton::Left, col, row).unwrap();
    t.mouse_move(col + 1, row).unwrap();
    for _ in 0..8 {
        t.scroll(col, row, Scroll::Down).unwrap();
    }

    t.wait_until(|s| find(s, "First").is_none() && find(s, "Second 20").is_some())
        .unwrap();
    t.mouse_move(col, 1).unwrap();
    t.mouse_up(MouseButton::Left, col, 1).unwrap();
    copied(&mut t, "First 38\nFirst 39\nFirst 40");
    quit(t);
}

// What stands in for a body is Postal's and no text of the mail.
#[test]
fn in_reading_the_row_in_place_of_a_body_starts_no_highlight() {
    let server = FakeImap::start(thread_mail());
    server.refuse_body(FIRST_UID);
    let home = Home::for_server(&server);
    let mut t = spawn_with(&home, &Browser::new(), &[]);
    t.wait_until(|s| s.contains("Second 01")).unwrap();
    t.send(Key::Enter).unwrap();
    let screen = t
        .snapshot_after(|s| find(s, "Couldn't load").is_some() && find(s, "Second 01").is_some())
        .unwrap();
    let (col, row) = at(&screen, "Couldn't load");
    t.drag(MouseButton::Left, col, row, col, 1).unwrap();
    rest();
    assert_eq!(highlighted(&t.screen()), "");
    quit(t);
}

#[test]
fn in_reading_a_highlight_stays_in_its_message() {
    let server = FakeImap::start(thread_mail());
    let home = Home::for_server(&server);
    let mut t = reading(&server, &home);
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
    // The first frame at a new size may still lack it.
    rest();
    let screen = t.snapshot_after(|s| s.contains("Newer")).unwrap();
    assert_eq!(highlighted(&screen), "");
    quit(t);
}

// A reply takes the Preview over, and the Highlight does not come back with
// the Message it was on.
#[test]
fn a_highlight_stays_gone_when_its_message_shows_again() {
    let mail = |subject, body, date| {
        FakeMessage::new("Ada", subject, date)
            .in_thread(0)
            .body(FakeBody::plain(body))
    };
    let server = FakeImap::start(vec![mail("Plans", "The coast", "2024-11-18T09:00:00Z")]);
    let home = Home::for_server(&server);
    let mut t = spawn_with(&home, &Browser::new(), &[]);
    t.wait_until(|s| find(s, "The coast").is_some()).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    drag(&mut t, "The coast", "The coast");
    t.wait_until(|s| highlighted(s) == "The coast").unwrap();

    server.deliver(mail("Re: Plans", "The hills", "2024-11-19T09:00:00Z"));
    t.wait_until(|s| find(s, "The hills").is_some() && highlighted(s).is_empty())
        .unwrap();
    server.expunge(FIRST_UID + 1);
    t.wait_until(|s| find(s, "The coast").is_some()).unwrap();
    rest();
    assert_eq!(highlighted(&t.screen()), "");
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
    let whole = format!("Long {}end", "word ".repeat(30));
    copied(&mut t, &whole);
    // From its first row and from the next alike, and the first field too.
    let from = at(&t.screen(), "me@");
    rest();
    clicks(&mut t, 3, from);
    rest();
    assert_eq!(highlighted(&t.screen()), "me@example.com");
    clicks(&mut t, 3, (subject.0, subject.1 + 1));
    copied(&mut t, &whole);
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
