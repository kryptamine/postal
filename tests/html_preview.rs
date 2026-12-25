//! The text View of HTML mail, from anonymised `.eml` fixtures built on the
//! patterns of a corpus of real Gmail Messages. `v` switches to it.

use crate::support;

use std::time::{Duration, Instant};

use support::{
    fake_body::FakeBody,
    fake_imap::{FakeImap, FakeMessage},
    home::Home,
    quit,
    rendered::{html, page},
};
use termlens::{Key, Screen, Terminal};

fn postal(home: &Home, (cols, rows): (u16, u16), no_color: bool) -> Terminal {
    let builder = home.terminal().size(cols, rows);
    let builder = if no_color {
        builder.env("NO_COLOR", "1")
    } else {
        builder
    };

    builder.spawn(env!("CARGO_BIN_EXE_postal")).unwrap()
}

fn helped(screen: &Screen) -> bool {
    screen.contains(" Help ") && screen.contains("esc close")
}

fn fixture(name: &str) -> FakeBody {
    let path = format!("{}/tests/fixtures/{name}.eml", env!("CARGO_MANIFEST_DIR"));
    FakeBody::eml(&std::fs::read(path).unwrap())
}

fn preview(body: FakeBody, size: (u16, u16), shown: &str) -> Screen {
    preview_in(body, size, shown, false)
}

/// The screen once the one Message in the Inbox, `body`, shows `shown` in
/// the text View and sync is done.
fn preview_in(body: FakeBody, size: (u16, u16), shown: &str, no_color: bool) -> Screen {
    let message = FakeMessage::new("Sender", "Subject", "2024-11-18T09:00:00Z").body(body);
    let server = FakeImap::start(vec![message]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, size, no_color);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !server.commands().iter().any(|c| c == "IDLE") {
        assert!(Instant::now() < deadline, "timed out");
        std::thread::sleep(Duration::from_millis(10));
    }

    t.send(Key::Char('v')).unwrap();
    // The Rendered View shows the same words: once the help popup, asked for
    // after it, came and went, the text View is on.
    t.send(Key::Char('?')).unwrap();
    t.wait_until(helped).unwrap();
    t.send(Key::Char('?')).unwrap();
    t.wait_until(|s| !helped(s)).unwrap();
    // Side by side, the list's Snippet holds the mail's words before the Preview.
    let screen = t
        .snapshot_after(|s| {
            let beside = s.row_text(0).contains("┐┌");
            let text = if beside { pane(s).join("\n") } else { s.text() };
            text.contains(shown)
        })
        .unwrap();
    quit(t);
    screen
}

// A card captions its linked picture with the same title, so the picture
// goes; a picture whose alt says something else stays.
#[test]
fn a_card_shows_its_title_once() {
    let body = FakeBody::text(
        "html",
        "7bit",
        "<table><tr><td><a href=\"https://a.example/1\"><img src=\"c.jpg\" \
         alt=\"AI for App Building &amp; Deployment\"></a></td></tr></table>\n\
         <table><tr><td><a href=\"https://a.example/2\">AI for App Building \
         &amp; Deployment</a></td></tr></table>\n\
         <p><a href=\"https://a.example/3\"><img src=\"d.jpg\" alt=\"Sale\"></a></p>\
         <p>Rust in Action</p>",
    );
    let screen = preview(body, (120, 20), "Rust in Action");
    let text = screen.rect_text(43.., ..);
    assert_eq!(text.matches("AI for App Building").count(), 1, "{text}");
    assert!(text.contains("[Sale]"), "{text}");
}

// Too narrow for its columns, each row stacks as `Header: value` lines,
// and the icon-only and empty cells are dropped.
#[test]
fn a_data_table_too_wide_stacks_its_rows() {
    let screen = preview(fixture("receipt"), (60, 50), "orders page");
    insta::assert_snapshot!(screen.with_styles());
}

// HTML colours assume a white background: the Preview ignores them and
// keeps only its own semantic styles, which `NO_COLOR` strips too.
#[test]
fn no_color_keeps_only_the_modifiers() {
    let body = FakeBody::text(
        "html",
        "7bit",
        "<p style=\"color:#ff0000\">Red <b>bold</b> <i>italic</i> \
         <a href=\"https://a.example\">link</a> <code>code</code></p>",
    );
    let screen = preview_in(body, (120, 12), "Red bold italic link code", true);
    insta::assert_snapshot!(screen.with_styles());
}

/// About 400 KB of newsletter, as the largest Messages in the corpus.
fn large_newsletter() -> String {
    let article = "<table role=\"presentation\" width=\"100%\"><tr><td style=\"font-size:0\">\
        <div style=\"font-size:16px\"><h2>Story NUMBER</h2><p>Lorem ipsum dolor sit amet, \
        <b>consectetur</b> adipiscing elit, sed do eiusmod tempor incididunt ut labore et \
        dolore magna aliqua. <a href=\"https://news.example/NUMBER\">Read more</a></p>\
        </div></td></tr></table>\n";
    let mut html = String::from("<html><body><p>The very first line</p>\n");
    let mut number = 0;
    while html.len() < 400 * 1024 {
        number += 1;
        html.push_str(&article.replace("NUMBER", &number.to_string()));
    }

    html.push_str("</body></html>");
    html
}

/// Whether the Preview, right of the list at 120 columns, shows `text`.
fn in_preview(screen: &Screen, text: &str) -> bool {
    screen.rect_text(43.., ..).contains(text)
}

// Rendering runs off the UI thread: while the large Message renders, the
// keys still move the selection and draw the other Preview.
#[test]
fn a_large_message_renders_without_blocking_frames() {
    let server = FakeImap::start(vec![
        FakeMessage::new("Sender", "Small", "2024-11-17T09:00:00Z")
            .body(FakeBody::plain("A small body")),
        FakeMessage::new("Sender", "Large", "2024-11-18T09:00:00Z").body(FakeBody::text(
            "html",
            "7bit",
            large_newsletter(),
        )),
    ]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, (120, 30), false);
    t.wait_until(|s| s.contains(" 1/2 ")).unwrap();
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| s.contains(" 2/2 ") && in_preview(s, "A small body"))
        .unwrap();
    t.send(Key::Char('k')).unwrap();
    t.wait_until(|s| s.contains(" 1/2 ") && in_preview(s, "The very first line"))
        .unwrap();
    quit(t);
}

/// A newsletter of about 100 KB whose first line names it.
fn newsletter(number: usize) -> String {
    let article = "<table role=\"presentation\" width=\"100%\"><tr><td><div>\
        <h2>Story</h2><p>Lorem ipsum dolor sit amet, <b>consectetur</b> adipiscing \
        elit. <a href=\"https://news.example/story\">Read more</a></p></div></td></tr></table>\n";
    let mut html = format!("<html><body><p>Issue {number} begins</p>\n");
    while html.len() < 100 * 1024 {
        html.push_str(article);
    }

    html.push_str("</body></html>");
    html
}

// Scrolled past, each newsletter is still laid out, but after the one the
// selection stops on: in arrival order it came seconds later.
#[test]
fn the_preview_stopped_on_is_rendered_before_those_scrolled_past() {
    const ISSUES: usize = 40;
    let messages = (1..=ISSUES)
        .map(|number| {
            let date = format!("2024-10-01T09:{number:02}:00Z");
            FakeMessage::new("Sender", &format!("Issue {number}"), &date).body(FakeBody::text(
                "html",
                "7bit",
                newsletter(number),
            ))
        })
        .collect();
    let server = FakeImap::start(messages);
    let home = Home::for_server(&server);
    let started = Instant::now();
    let mut t = postal(&home, (120, 40), false);
    t.wait_until(|s| {
        s.contains(&format!(" 1/{ISSUES} ")) && in_preview(s, &format!("Issue {ISSUES} begins"))
    })
    .unwrap();
    // One newsletter on this machine, and more: the render under way and the
    // one stopped on take less than three, those scrolled past far longer.
    let one = started.elapsed();

    for _ in 1..ISSUES {
        t.send(Key::Char('j')).unwrap();
        std::thread::sleep(Duration::from_millis(30));
    }

    let stopped = Instant::now();
    let screen = t
        .snapshot_after(|s| {
            s.contains(&format!(" {ISSUES}/{ISSUES} ")) && in_preview(s, "Issue 1 begins")
        })
        .unwrap();
    let waited = stopped.elapsed();
    let most = Duration::from_secs(3).max(one * 3);
    assert!(waited < most, "{waited:?} of {most:?}\n{screen}");
    quit(t);
}

/// The Preview's rows right of the list, trailing blanks cut.
fn pane(screen: &Screen) -> Vec<String> {
    screen
        .rect_text(43.., ..)
        .lines()
        .map(|line| line.trim_end().to_owned())
        .collect()
}

// Mail hides a preheader in more ways than `display:none`; a style that
// only resembles one, a half opacity or a lone `overflow`, still shows.
#[test]
fn text_hidden_by_any_style_mail_uses_is_left_out() {
    let body = page("text-hidden-by-any-style-mail-uses-is-left-out");
    let screen = preview(body, (120, 20), "The end");
    let text = pane(&screen).join("\n");
    for ghost in ["Ghost one", "Ghost two", "Ghost three"] {
        assert!(!text.contains(ghost), "{ghost}\n{text}");
    }

    for shown in ["Shown one", "Shown two", "Shown three"] {
        assert!(text.contains(shown), "{shown}\n{text}");
    }
}

// A tracking pixel says nothing, by attribute or by style; a picture sized
// by its style is no pixel.
#[test]
fn a_linked_tracking_pixel_shows_no_alt() {
    let body = page("a-linked-tracking-pixel-shows-no-alt");
    let screen = preview(body, (120, 20), "The end");
    let text = pane(&screen).join("\n");
    assert!(!text.contains("[Tracker]"), "{text}");
    assert!(!text.contains("[Beacon]"), "{text}");
    assert!(text.contains("[Hero]"), "{text}");
}

// Only a link of nothing but pictures can repeat a caption: one with words
// of its own stays, whatever follows it.
#[test]
fn a_link_with_words_is_kept_before_a_caption_like_its_picture() {
    let body = page("a-link-with-words-is-kept-before-a-caption-like-its-picture");
    let screen = preview(body, (120, 20), "The end");
    let text = pane(&screen).join("\n");
    assert!(text.contains("Shop the range"), "{text}");
}

// A table of one row lays the mail out, as columns do: each cell reads as
// a block of its own.
#[test]
fn the_cells_of_a_one_row_table_stack() {
    let body = page("the-cells-of-a-one-row-table-stack");
    let screen = preview(body, (120, 20), "The end");
    let rows = pane(&screen);
    assert!(
        rows.iter()
            .any(|r| r.contains("Alpha cell") && !r.contains("Beta cell")),
        "{}",
        rows.join("\n")
    );
    assert!(
        rows.iter().any(|r| r.contains("Beta cell")),
        "{}",
        rows.join("\n")
    );
}

// The `[alt]` of each picture in a cell takes room on its line too: a row
// of them leaves the table too wide for its columns.
#[test]
fn pictures_in_a_data_table_count_towards_its_width() {
    let body = page("pictures-in-a-data-table-count-towards-its-width");
    let screen = preview(body, (120, 30), "The end");
    let text = pane(&screen).join("\n");
    assert!(text.contains("Item: Book"), "{text}");
}

#[test]
fn an_ordered_list_numbers_its_items() {
    let body = page("an-ordered-list-numbers-its-items");
    let screen = preview(body, (120, 20), "The end");
    let text = pane(&screen).join("\n");
    assert!(text.contains("1. First step"), "{text}");
    assert!(text.contains("2. Second step"), "{text}");
}

// An image is its alt in brackets, muted below the mail's own words.
#[test]
fn the_alt_of_a_linked_image_is_muted() {
    let body = page("the-alt-of-a-linked-image-is-muted");
    let screen = preview(body, (120, 20), "Words");
    let style = |text| {
        let (row, col) = find(&screen, text);
        screen.cell(row, col).unwrap().style().dim
    };
    assert!(style("[Logo]"), "{}", screen.with_styles());
    assert!(!style("Words"), "{}", screen.with_styles());
}

// Text a mail hides takes no room in a data table either: hidden, it
// leaves the columns narrow enough to stay side by side.
#[test]
fn hidden_text_in_a_data_table_takes_no_width() {
    let body = page("hidden-text-in-a-data-table-takes-no-width");
    let screen = preview(body, (120, 20), "The end");
    let text = pane(&screen).join("\n");
    assert!(text.contains("Book"), "{text}");
    assert!(!text.contains("Item: Book"), "{text}");
}

/// The row and column where `text` starts, right of the list.
fn find(screen: &Screen, text: &str) -> (u16, u16) {
    (0..screen.rows())
        .find_map(|row| {
            let line: Vec<char> = screen.row_text(row).chars().collect();
            let needle: Vec<char> = text.chars().collect();
            let col = (43..line.len()).find(|&c| line[c..].starts_with(&needle))?;
            Some((row, u16::try_from(col).unwrap()))
        })
        .unwrap_or_else(|| panic!("no {text:?} in\n{}", screen.text()))
}

// A line of code too long for the pane goes on below, and stays code.
#[test]
fn a_wrapped_line_of_preformatted_code_stays_code() {
    let body = page("a-wrapped-line-of-preformatted-code-stays-code");
    let screen = preview(body, (120, 20), "The end");
    let (first, start) = find(&screen, "token00");
    let (wrapped, end) = find(&screen, "wrapend");
    assert!(wrapped > first, "{}", screen.text());
    let style = |row, col| screen.cell(row, col).unwrap().style().fg;
    assert_eq!(
        style(wrapped, end),
        style(first, start),
        "{}",
        screen.with_styles()
    );
}

// Nested by the thousand, a mail ran the render thread out of stack, which
// ended Postal, and again each time it was opened. Its words are still shown.
#[test]
fn a_mail_nested_by_the_thousand_shows_its_words() {
    let nested = format!("<p>Before</p>{}Deep words", "<div>".repeat(5_000));
    let screen = preview(html(&nested), (120, 40), "Deep words");
    assert!(in_preview(&screen, "Before"), "{}", screen.text());
}
