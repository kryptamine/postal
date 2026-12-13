//! The rendered View of HTML mail: its layout on the cell grid, in colours
//! moved onto the terminal's background.

use crate::support;

use support::rendered::{
    DEFAULT, LIGHT, Run, at, bg, fixture, html, page, pane, preview, quit, started,
};
use termlens::{Color, Key, Screen};

// Box edges snap to rows: every row separator of the table shows, and the
// button's label sits in the middle row of its block.
#[test]
fn a_statement_keeps_its_table_rules_and_centres_its_button() {
    let screen = preview(fixture("statement"), &DEFAULT, "Never share");
    let rows = pane(&screen);
    let rules = rows.iter().filter(|row| row.contains("────────")).count();
    assert!(rules >= 5, "{}", rows.join("\n"));
    insta::assert_snapshot!(screen.with_styles());
}

// A light terminal keeps the same layout; the near-black button and the
// yellow rule darken or lighten only as far as they must to show.
#[test]
fn a_statement_on_a_light_terminal() {
    let run = Run {
        background: LIGHT,
        ..DEFAULT
    };

    let screen = preview(fixture("statement"), &run, "Never share");
    insta::assert_snapshot!(screen.with_styles());
}

// A mid-grey terminal is read channel by channel: text moves toward black,
// which stands further from it than white does.
#[test]
fn a_statement_on_a_grey_terminal() {
    let run = Run {
        background: (128, 128, 128),
        ..DEFAULT
    };

    let screen = preview(fixture("statement"), &run, "Never share");
    insta::assert_snapshot!(screen.with_styles());
}

// `v` switches every HTML Preview to the text View and back.
#[test]
fn v_switches_between_the_rendered_and_the_text_view() {
    let body = page("v-switches-between-the-rendered-and-the-text-view");
    let (mut t, _server) = started(body, &DEFAULT);
    let side_by_side = |s: &Screen| {
        pane(s)
            .iter()
            .any(|r| r.contains("Left column") && r.contains("Right column"))
    };

    let stacked = |s: &Screen| !side_by_side(s) && s.contains("Right column");
    t.wait_until(side_by_side).unwrap();
    t.send(Key::Char('v')).unwrap();
    t.wait_until(stacked).unwrap();
    t.send(Key::Char('v')).unwrap();
    t.wait_until(side_by_side).unwrap();
    quit(t);
}

// A rule is one line: four borders a cell thick drew an empty box instead,
// whether written as `<hr>` or an empty bordered `<div>`.
#[test]
fn a_rule_is_one_line() {
    let body = page("a-rule-is-one-line");
    let screen = preview(body, &DEFAULT, "Below");
    let rows = pane(&screen);
    let row = |text: &str| rows.iter().position(|r| r.contains(text)).unwrap();
    assert_eq!(row("Middle") - row("Above"), 4, "{}", rows.join("\n"));
    assert_eq!(row("Below") - row("Middle"), 4, "{}", rows.join("\n"));
    assert!(
        rows[row("Above") + 2].contains("────"),
        "{}",
        rows.join("\n")
    );
    assert!(
        rows[row("Middle") + 2].contains("────"),
        "{}",
        rows.join("\n")
    );
    assert!(!rows.iter().any(|r| r.contains('┌')), "{}", rows.join("\n"));
}

// A border is a row of its own: padding short of a row under it only made a
// box two rows taller.
#[test]
fn padding_under_a_border_adds_no_blank_row() {
    let body = page("padding-under-a-border-adds-no-blank-row");
    let screen = preview(body, &DEFAULT, "Run 12");
    let (row, _) = at(&screen, "Run 12");
    assert!(screen.row_text(row - 1).contains('┌'), "{}", screen.text());
    assert!(screen.row_text(row + 1).contains('└'), "{}", screen.text());
}

// A transparent border never shows; a cell thick it boxed a button's label
// in a frame of the terminal's own colour.
#[test]
fn a_transparent_border_takes_no_room() {
    let body = page("a-transparent-border-takes-no-room");
    let screen = preview(body, &DEFAULT, "Learn more");
    assert!(
        !pane(&screen)
            .iter()
            .any(|r| r.contains('┌') || r.contains('│')),
        "{}",
        screen.text()
    );
}

// A border a cell thick is drawn round a box's background, as a 1px one
// looks, not on top of it.
#[test]
fn a_box_background_stays_inside_its_border() {
    let body = page("a-box-background-stays-inside-its-border");
    let screen = preview(body, &DEFAULT, "Inside");
    let (row, col) = at(&screen, "Inside");
    assert!(matches!(bg(&screen, row, col), Color::Rgb(..)));
    assert_eq!(
        bg(&screen, row - 1, col),
        Color::Default,
        "{}",
        screen.text()
    );
}

// Columns of a fluid layout stand on the baseline, which only images of one
// height kept level: without them the cards rose and fell in a zigzag.
#[test]
fn fluid_columns_line_up_at_the_top() {
    let column = |lines: &str| {
        format!(
            "<div style=\"display:inline-block;width:45%\"><table><tr><td>{lines}</td></tr></table></div>"
        )
    };
    let body = html(&format!(
        "<div>{}{}</div>",
        column("Left card"),
        column("Right card<br>second line<br>third line")
    ));
    let screen = preview(body, &DEFAULT, "third line");
    assert_eq!(
        at(&screen, "Left card").0,
        at(&screen, "Right card").0,
        "{}",
        screen.text()
    );
}

// `colspan="0"` is one column in HTML; litehtml took the cell's width from
// the column before the first, outside its grid, and wrapped it word by word.
#[test]
fn a_cell_spanning_no_columns_spans_one() {
    let body = page("a-cell-spanning-no-columns-spans-one");
    let screen = preview(body, &DEFAULT, "three");
    assert!(
        pane(&screen)
            .iter()
            .any(|r| r.contains("One two ") && r.contains('B')),
        "{}",
        screen.text()
    );
}

// A `rowspan` past the table's last row gave the row no height, and the
// words after the table were drawn over the cell's.
#[test]
fn a_cell_spanning_past_the_last_row_keeps_its_height() {
    let body = page("a-cell-spanning-past-the-last-row-keeps-its-height");
    let screen = preview(body, &DEFAULT, "After the table");
    let (third, after) = (
        at(&screen, "Third line").0,
        at(&screen, "After the table").0,
    );
    assert!(at(&screen, "Second line").0 < third, "{}", screen.text());
    assert!(third < after, "{}", screen.text());
}

// A mail has no page height to take a share of: `height: 100%` took the
// layout's viewport, and the box stood a thousand rows high.
#[test]
fn a_percentage_height_is_the_height_of_what_it_holds() {
    let body = page("a-percentage-height-is-the-height-of-what-it-holds");
    let screen = preview(body, &DEFAULT, "After");
    let rows = pane(&screen);
    let row = |text: &str| rows.iter().position(|r| r.contains(text)).unwrap();
    assert_eq!(row("After") - row("Inside"), 3, "{}", rows.join("\n"));
}

// Mail spaces its blocks with rows of padding: one blank row sets two
// blocks apart as well as eight, and a frame's edge needs none inside it.
#[test]
fn a_run_of_blank_rows_is_one() {
    let body = page("a-run-of-blank-rows-is-one");
    let screen = preview(body, &DEFAULT, "Below");
    let rows = pane(&screen);
    let row = |text: &str| rows.iter().position(|r| r.contains(text)).unwrap();
    // A blank row and the frame's edge.
    assert_eq!(row("Inside") - row("Above"), 3, "{}", rows.join("\n"));
    assert_eq!(row("Below") - row("Inside"), 3, "{}", rows.join("\n"));
}

// The rule under Reading's pinned header covers a button scrolled beneath
// it: the button's background left on the rule drew a block across it.
#[test]
fn the_rule_under_a_pinned_header_hides_a_background_under_it() {
    let filler = "<p>Filler</p>".repeat(40);
    let body = html(&format!(
        "<p>One</p><p>Two</p><p>Three</p>\
         <div style=\"color:#fff;background:#0a66c2\">Button</div><p>After</p>{filler}"
    ));
    let (mut t, _server) = started(body, &DEFAULT);
    t.wait_until(|s| s.contains("Button")).unwrap();
    t.send(Key::Enter).unwrap();
    let screen = t
        .snapshot_after(|s| !s.contains(" Inbox ") && s.contains("Button"))
        .unwrap();
    let row = |s: &Screen, text: &str| (0..s.rows()).find(|&r| s.row_text(r).contains(text));
    let (button, after) = (
        row(&screen, "Button").unwrap(),
        row(&screen, "After").unwrap(),
    );

    // The rule is the third row of the pane's text.
    let scroll = button - 3;
    for _ in 0..scroll {
        t.send(Key::Char('j')).unwrap();
    }

    let screen = t
        .snapshot_after(|s| s.row_text(after - scroll).contains("After"))
        .unwrap();
    assert!(screen.row_text(3).starts_with('├'), "{}", screen.text());
    for col in 0..screen.cols() {
        assert_eq!(bg(&screen, 3, col), Color::Default, "{}", screen.text());
    }

    t.send(Key::Char('q')).unwrap();
    t.wait_until(|s| s.contains(" Inbox ")).unwrap();
    quit(t);
}
