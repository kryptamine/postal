//! The titles of HTML mail in the rendered View, told by the size of the
//! words under them.

use crate::support;

use support::rendered::{DEFAULT, at, fg, html, page, preview};
use termlens::Color;

// The body under 13 px is not counted as one, so the titles were taken for
// it and read as plain words.
#[test]
fn a_title_over_small_words_takes_the_title_style() {
    let body = page("a-title-over-small-words-takes-the-title-style");
    let screen = preview(body, &DEFAULT, "Another title");
    let colour = |text: &str| {
        let (row, col) = at(&screen, text);
        fg(&screen, row, col)
    };

    for title in ["A title of", "Another title"] {
        assert_eq!(colour(title), Color::Indexed(4), "{}", screen.with_styles());
    }

    assert_eq!(colour("From new builds"), Color::Default);
}

// A body set large over a smaller footer, and a word set large in a line,
// are no titles.
#[test]
fn large_words_that_head_nothing_are_no_title() {
    let body = page("large-words-that-head-nothing-are-no-title");
    let screen = preview(body, &DEFAULT, "20%");
    for words in ["Opening words", "of a mail", "20%"] {
        let (row, col) = at(&screen, words);
        assert_eq!(
            fg(&screen, row, col),
            Color::Default,
            "{}",
            screen.with_styles()
        );
    }
}

// Two cards in a row have their titles in one table row and their words in
// the next.
#[test]
fn titles_side_by_side_take_the_title_style() {
    let words = "Words of the card that go on for a while, enough for a body.";
    let title = |text| format!("<td style=\"font-size:18px\">{text}</td>");
    let text = format!("<td style=\"font-size:12px\">{words}</td>");
    let body = html(&format!(
        "<table width=\"600\"><tr>{}{}</tr><tr>{text}{text}</tr></table>",
        title("Card one"),
        title("Card two"),
    ));
    let screen = preview(body, &DEFAULT, "Card two");
    for title in ["Card one", "Card two"] {
        let (row, col) = at(&screen, title);
        assert_eq!(
            fg(&screen, row, col),
            Color::Indexed(4),
            "{}",
            screen.with_styles()
        );
    }
}
