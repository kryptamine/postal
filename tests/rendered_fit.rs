//! HTML mail too wide for the pane: what the rendered View lets go of
//! before the text View takes it.

use crate::support;

use support::rendered::{DEFAULT, at, bg, html, page, pane, preview, quit, started};
use termlens::{Color, Screen};

// A layout that loses text past the pane however it is loosened shows
// in the text View instead.
#[test]
fn a_mail_too_wide_for_the_pane_falls_back_to_text() {
    let body = page("a-mail-too-wide-for-the-pane-falls-back-to-text");
    let (mut t, _server) = started(body, &DEFAULT);
    let shown = |s: &Screen| pane(s).iter().any(|r| r.contains("View run"));
    let screen = t.snapshot_after(shown).unwrap();
    quit(t);
    let (row, col) = at(&screen, "View run");
    assert_eq!(bg(&screen, row, col), Color::Default, "{}", screen.text());
}

// A mail made for 600 px fixes its widths and forbids wrapping, and lost
// its right edge in a narrow pane. Laid out again without them it fits.
#[test]
fn a_mail_wider_than_the_pane_lets_go_of_its_fixed_widths() {
    let body = page("a-mail-wider-than-the-pane-lets-go-of-its-fixed-widths");
    let screen = preview(body, &DEFAULT, "Right column");
    let (row, col) = at(&screen, "Right column");
    assert!(
        screen.row_text(row).contains("Left column"),
        "{}",
        screen.text()
    );
    assert!(matches!(bg(&screen, row, col), Color::Rgb(..)));
}

// A legend's square lost its width with the others and stood one column
// wide against its name, a bar: it is two columns, and a column off.
#[test]
fn a_swatch_is_a_square_set_off_its_name() {
    let body = page("a-swatch-is-a-square-set-off-its-name");
    let screen = preview(body, &DEFAULT, "3 errors");
    let (row, col) = at(&screen, "eris-api");
    let filled: Vec<bool> = (col - 4..col)
        .map(|c| matches!(bg(&screen, row, c), Color::Rgb(..)))
        .collect();
    assert_eq!(filled, [false, true, true, false], "{}", screen.text());
}

// Mobile styles fix widths for a phone, and a pane just under their
// breakpoint showed the mail in a column half its width.
#[test]
fn a_mail_set_for_a_phone_takes_its_desktop_layout() {
    let body = page("a-mail-set-for-a-phone-takes-its-desktop-layout");
    let screen = preview(body, &DEFAULT, "phone");
    let (first, last) = (at(&screen, "A line").0, at(&screen, "phone").0);
    assert_eq!(first, last, "{}", screen.text());
}

// An address longer than the pane has no space to wrap at: it breaks after
// its own marks, and every piece of it shows.
#[test]
fn a_word_longer_than_the_pane_breaks() {
    let address = format!("https://shop.example/{}end", "orders/2024/".repeat(8));
    let body = html(&format!(
        "<p>{address}</p><a href=\"https://ci.example\" \
         style=\"background:#1f883d;color:#fff\">View run</a>"
    ));
    let screen = preview(body, &DEFAULT, "View run");
    let (row, col) = at(&screen, "View run");
    assert!(matches!(bg(&screen, row, col), Color::Rgb(..)));
    let shown: String = pane(&screen).iter().map(|r| r.trim()).collect();
    assert!(shown.contains(&address), "{}", screen.text());
}

// Columns that cannot shrink into the pane stack, as a narrow screen shows
// them, where the text View would drop every colour and frame.
#[test]
fn columns_too_wide_for_the_pane_stack() {
    let cell = "<td style=\"background:#1f883d;color:#fff\">Column-number-N</td>";
    let cells: String = ["1", "2", "3", "4", "5", "6"]
        .map(|n| cell.replace('N', n))
        .concat();
    let screen = preview(
        html(&format!("<table><tr>{cells}</tr></table>")),
        &DEFAULT,
        "Column-number-6",
    );
    let (first, _) = at(&screen, "Column-number-1");
    let (last, _) = at(&screen, "Column-number-6");
    assert_eq!(last - first, 5, "{}", screen.text());
    // The fill they share is a section, which the rendered View frames.
    assert!(
        screen.row_text(first - 1).contains('┌'),
        "{}",
        screen.text()
    );
}

// Mail servers put a `<wbr>` in a long address for the line to break at.
#[test]
fn a_long_address_breaks_at_its_wbr() {
    let filler = "word ".repeat(9);
    let body = html(&format!(
        "<p>{filler}long.address.of.a.person<wbr>@mail.example.com</p>"
    ));
    let screen = preview(body, &DEFAULT, "@mail.example.com");
    let rows = pane(&screen);
    assert!(
        rows.iter().any(|r| r.trim() == "@mail.example.com"),
        "{}",
        rows.join("\n")
    );
}

// The rule is the row's: under every cell it would cut the row in pieces.
#[test]
fn a_stacked_row_keeps_one_rule() {
    let body = page("a-stacked-row-keeps-one-rule");
    let screen = preview(body, &DEFAULT, "limaooooooooo");
    let rows = pane(&screen);
    // The frame of the pane itself starts a column earlier.
    let rules = rows.iter().filter(|r| r.starts_with(" ─")).count();
    assert_eq!(rules, 2, "{}", rows.join("\n"));
    let (last, _) = at(&screen, "foxtrotooooooooo");
    assert_eq!(at(&screen, "golfooooooooo").0, last + 2);
}

// The sizes a form asks for would push the rest of the mail out of reach.
#[test]
fn form_controls_keep_to_a_few_rows() {
    let body = page("form-controls-keep-to-a-few-rows");
    let screen = preview(body, &DEFAULT, "After");
    let text = screen.text();
    for shown in [
        "Chosen ▾",
        "✓",
        "Listed",
        "Field",
        "First line",
        "Third line",
    ] {
        assert!(screen.contains(shown), "no {shown:?} in\n{text}");
    }

    assert!(
        at(&screen, "After").0 - at(&screen, "Before").0 < 30,
        "{text}"
    );
}

// Three blocks of 183 px and two spaces fit 560 px in a browser. A space
// here is a cell, twice as wide, and the third block wrapped.
#[test]
fn columns_that_fit_in_px_stand_in_one_row() {
    let body = page("columns-that-fit-in-px-stand-in-one-row");
    let screen = preview(body, &DEFAULT, "planning");
    let row = at(&screen, "Course on building").0;
    assert_eq!(at(&screen, "Course on research").0, row);
    assert_eq!(at(&screen, "Course on planning").0, row);
}

// Padding of 12 px is two columns, 16 px: 24 px more than the mail counted
// on pushed the last block under the first.
#[test]
fn padded_columns_that_fit_in_px_stand_in_one_row() {
    let body = page("padded-columns-that-fit-in-px-stand-in-one-row");
    let screen = preview(body, &DEFAULT, "plans");
    let row = at(&screen, "Course on building").0;
    assert_eq!(at(&screen, "Course on research").0, row);
    assert_eq!(at(&screen, "Course on plans").0, row);
}

// The space between two columns takes no cell, but the words of one that
// has no padding still stand off the next one's.
#[test]
fn words_that_fill_a_column_stand_off_the_next() {
    let body = page("words-that-fill-a-column-stand-off-the-next");
    let screen = preview(body, &DEFAULT, "Second column");
    let (row, col) = at(&screen, "Second column");
    assert_eq!(at(&screen, "A line that fills").0, row);
    let before = screen.cell(row, col - 1).unwrap().contents();
    assert_eq!(before.trim(), "", "{}", screen.text());
}

// The words of one box share their styles in litehtml: hiding the space
// between two columns hid the paragraph over them.
#[test]
fn words_before_a_row_of_columns_stay() {
    let body = page("words-before-a-row-of-columns-stay");
    let screen = preview(body, &DEFAULT, "Tail");
    let words = at(&screen, "First words of the paragraph").0;
    assert!(words < at(&screen, "Block").0, "{}", screen.text());
    assert_eq!(at(&screen, "One").0, at(&screen, "Two").0);
}

// A row's height is its least one. Kept on the block it is stacked into,
// it laid the next cell over the words that did not fit in it.
#[test]
fn a_stacked_cell_is_as_high_as_its_words() {
    let body = page("a-stacked-cell-is-as-high-as-its-words");
    let screen = preview(body, &DEFAULT, "Under Kappa");
    for name in ["Alpha", "Bravo", "Delta", "Gamma", "Kappa"] {
        let row = at(&screen, &format!("{name}-")).0;
        let under = at(&screen, &format!("Under {name}")).0;
        assert_eq!(under, row + 1, "{}", screen.text());
    }
}

// A word longer than its column takes the room of the next ones, so the
// row still wraps: closed up, the last column would run past its box.
#[test]
fn a_column_with_a_longer_word_keeps_its_own_row() {
    let body = page("a-column-with-a-longer-word-keeps-its-own-row");
    let screen = preview(body, &DEFAULT, "End");
    let row = at(&screen, "somebody.long@mail.example  Second").0;
    assert_eq!(at(&screen, "Third").0, row + 1, "{}", screen.text());
}
