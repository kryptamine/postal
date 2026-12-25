//! Buttons and badges in the rendered View of HTML mail: one shape for
//! each, whatever markup made them.

use crate::support;

use support::escape;
use support::rendered::{
    DEFAULT, Run, at, bg, fg, frames, html, page, pane, preview, quit, started,
};
use termlens::{Color, Key, Screen};

// litehtml split an inline around a block inside it even through an
// inline-block, which cut a link-wrapped button's box in two empty halves.
#[test]
fn a_link_around_an_inline_block_button_keeps_it_whole() {
    let body = page("a-link-around-an-inline-block-button-keeps-it-whole");
    let screen = preview(body, &DEFAULT, "Shop now");
    let (row, col) = at(&screen, "Shop now");
    assert!(matches!(bg(&screen, row, col), Color::Rgb(..)));
    for r in [row - 1, row + 1] {
        assert_eq!(bg(&screen, r, col), Color::Default, "{}", screen.text());
    }
}

// A filled button's padding was rows of fill and its border a row more: a
// slab three rows high or a label in a frame the fill was moved against.
#[test]
fn a_filled_button_is_one_row_with_no_border() {
    let body = page("a-filled-button-is-one-row-with-no-border");
    let screen = preview(body, &DEFAULT, "View run");
    let (row, col) = at(&screen, "View run");
    assert!(
        !pane(&screen).iter().any(|r| r.contains('┌')),
        "{}",
        screen.text()
    );
    assert!(matches!(bg(&screen, row, col), Color::Rgb(..)));
    for r in [row - 1, row + 1] {
        assert_eq!(bg(&screen, r, col), Color::Default, "row {r}");
    }
}

// A cell in the button's own fill, sized for the button, is part of it:
// with its `height: 50px` it stood as a slab of fill round the label.
#[test]
fn a_cell_in_the_fill_of_its_button_is_cut_back_with_it() {
    let body = page("a-cell-in-the-fill-of-its-button-is-cut-back-with-it");
    let screen = preview(body, &DEFAULT, "Explore courses");
    let (row, col) = at(&screen, "Explore courses");
    assert!(matches!(bg(&screen, row, col), Color::Rgb(..)));
    assert_eq!(
        bg(&screen, row, col - 4),
        Color::Default,
        "{}",
        screen.text()
    );
    for r in [row - 1, row + 1] {
        assert_eq!(bg(&screen, r, col), Color::Default, "row {r}");
    }
}

// Brands label one button in black and the next in white; white reads the
// same on every fill it reads on at all, and a yellow one keeps its black.
#[test]
fn a_button_is_labelled_in_white_where_white_reads() {
    let button = |fill: &str, label: &str| {
        format!(
            "<p><a href=\"https://shop.example/{label}\" style=\"display:inline-block;\
             background:{fill};color:#000c02;padding:12px 30px\">{label}</a></p>"
        )
    };

    let body = html(&format!(
        "<p>x</p>{}{}",
        button("#00a264", "Browse"),
        button("#ffd500", "Shop")
    ));
    let screen = preview(body, &DEFAULT, "Shop");
    let ink = |label: &str| {
        let (row, col) = at(&screen, label);
        fg(&screen, row, col)
    };

    assert_eq!(
        ink("Browse"),
        Color::Rgb(255, 255, 255),
        "{}",
        screen.text()
    );
    assert_ne!(ink("Shop"), Color::Rgb(255, 255, 255), "{}", screen.text());
}

// Mail draws a button as a fill, a border, a full-width slab or a tight
// box. Each is its label in bold on two cells of fill at either side.
#[test]
fn every_button_has_one_shape() {
    let body = page("every-button-has-one-shape");
    let screen = preview(body, &DEFAULT, "Outlined one");
    assert_eq!(frames(&screen), 0, "{}", screen.text());
    for label in ["Wide one", "Tight one", "Outlined one"] {
        let (row, col) = at(&screen, label);
        let end = col + u16::try_from(label.len()).unwrap();
        for filled in col - 2..end + 2 {
            assert!(
                matches!(bg(&screen, row, filled), Color::Rgb(..)),
                "{label} at {filled}"
            );
        }

        for bare in [col - 3, end + 2] {
            assert_eq!(bg(&screen, row, bare), Color::Default, "{label} at {bare}");
        }

        assert!(screen.cell(row, col).unwrap().style().bold, "{label}");
        assert_eq!(bg(&screen, row - 1, col), Color::Default, "{label}");
    }
}

// A bordered cell of a table that holds a link is a cell of data: only a
// table of one cell is a button built as a table.
#[test]
fn a_bordered_cell_with_a_link_is_no_button() {
    let body = page("a-bordered-cell-with-a-link-is-no-button");
    let screen = preview(body, &DEFAULT, "Download");
    let (row, col) = at(&screen, "Download");
    assert_eq!(bg(&screen, row, col), Color::Default, "{}", screen.text());
    assert!(screen.row_text(row - 1).contains('┌'), "{}", screen.text());
}

// A table sized with `height` round a filled button cell stretched the button
// into a three-row slab.
#[test]
fn a_table_height_round_a_button_collapses_with_it() {
    let body = page("a-table-height-round-a-button-collapses-with-it");
    let screen = preview(body, &DEFAULT, "Browse services");
    let (row, col) = at(&screen, "Browse services");
    assert!(matches!(bg(&screen, row, col), Color::Rgb(..)));
    for r in [row - 1, row + 1] {
        assert_eq!(bg(&screen, r, col), Color::Default, "row {r}");
    }
}

// A rounded button ends in half circles where the font has them: a pill,
// as the mail drew it, not a slab.
#[test]
fn a_rounded_button_has_round_ends_in_a_nerd_font() {
    let body = || page("a-rounded-button-has-round-ends-in-a-nerd-font");
    let nerd = Run {
        nerd: true,
        ..DEFAULT
    };

    let screen = preview(body(), &nerd, "Launch App");
    let rows = pane(&screen);
    let row = rows.iter().find(|r| r.contains("Launch App")).unwrap();
    assert!(
        row.contains("\u{e0b6}  Launch App  \u{e0b4}")
            || row.contains("\u{e0b6} Launch App \u{e0b4}"),
        "{row}"
    );
    let plain = preview(body(), &DEFAULT, "Launch App");
    assert!(!plain.contains("\u{e0b6}"), "{}", plain.text());
}

// Choosing Nerd Font icons in Settings lays the Preview out again: the
// ends of a button are glyphs of the font.
#[test]
fn a_nerd_font_chosen_in_settings_rounds_a_shown_button() {
    let body = page("a-rounded-button-has-round-ends-in-a-nerd-font");
    let (mut t, _server) = started(body, &DEFAULT);
    t.wait_until(|s| pane(s).iter().any(|row| row.contains("Launch App")))
        .unwrap();
    t.send(Key::Char(',')).unwrap();
    t.wait_until(|s| s.contains("Secrets")).unwrap();
    t.send(Key::Tab).unwrap();
    t.wait_until(|s| s.contains("auto ✓")).unwrap();
    t.send(Key::Down).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("nerd ✓")).unwrap();
    escape(&mut t, |s| !s.contains("Secrets") && s.contains("\u{e0b6}"));
    quit(t);
}

// The 1, 2, 3 of a mail's steps sat on squares of fill that read as
// blocks; the mark alone reads as a number, in ink and not in white.
#[test]
fn a_badge_loses_its_fill_to_its_mark() {
    let step = |n: u8, words: &str| {
        format!(
            "<table><tr><td><div style=\"background:#0b57d0;width:24px;height:24px;\
             border-radius:100px;color:#fff\">{n}</div></td><td>{words}</td></tr></table>"
        )
    };

    let body = html(&format!(
        "<p>x</p>{}{}",
        step(1, "Check your top pages"),
        step(2, "See which queries")
    ));
    let screen = preview(body, &DEFAULT, "See which queries");
    for (mark, words) in [('1', "Check your top pages"), ('2', "See which queries")] {
        let (row, col) = at(&screen, words);
        let line: Vec<char> = screen.row_text(row).chars().collect();
        let at_mark = (44..col).find(|&c| line[usize::from(c)] == mark);
        let at_mark = at_mark.unwrap_or_else(|| panic!("no {mark} in\n{}", screen.text()));
        assert_eq!(
            bg(&screen, row, at_mark),
            Color::Default,
            "{}",
            screen.text()
        );
        assert_ne!(
            fg(&screen, row, at_mark),
            Color::Rgb(255, 255, 255),
            "{mark}"
        );
    }
}

// litehtml reads a word's own fill as opaque black, so a label of one word
// stood in a filled box and was no button: a frame or a slab of padding.
#[test]
fn a_one_word_button_has_the_shape_of_any_other() {
    let body = html(
        "<p>x</p><p><a href=\"https://shop.example/save\" style=\"display:block;\
         border:1px solid #0b57d0;border-radius:8px;padding:12px;text-align:center\">\
         Save</a></p>",
    );
    let screen = preview(body, &DEFAULT, "Save");
    let (row, col) = at(&screen, "Save");
    assert_eq!(frames(&screen), 0, "{}", screen.text());
    assert!(
        matches!(bg(&screen, row, col), Color::Rgb(..)),
        "{}",
        screen.text()
    );
    for r in [row - 1, row + 1] {
        assert_eq!(bg(&screen, r, col), Color::Default, "row {r}");
    }
}

// A button built as a table pads its label with rows of `&nbsp;` in the
// label's font: each stood as a row of fill over and under it.
#[test]
fn a_spacer_row_inside_a_button_takes_no_row() {
    let spacer = "<tr><td colspan=\"3\" style=\"font-size:17px;height:8px\">&nbsp;</td></tr>";
    let body = html(&format!(
        "<p>x</p><table bgcolor=\"#81c645\" style=\"background:#81c645\">{spacer}<tr>\
         <td width=\"25\">&nbsp;</td><td><a href=\"https://vpn.example/get\" \
         style=\"color:#fff;display:block\">Get the app</a></td><td width=\"25\">&nbsp;</td>\
         </tr>{spacer}</table><p>y</p>"
    ));
    let screen = preview(body, &DEFAULT, "Get the app");
    let (row, col) = at(&screen, "Get the app");
    assert!(matches!(bg(&screen, row, col), Color::Rgb(..)));
    for r in [row - 1, row + 1] {
        assert_eq!(bg(&screen, r, col), Color::Default, "{}", screen.text());
    }
}

// A white fill on the link inside an outlined box shows nothing on a white
// page; counted as a fill, it kept the box a frame seven rows high.
#[test]
fn an_outlined_button_with_a_white_link_is_one_row() {
    let body = page("an-outlined-button-with-a-white-link-is-one-row");
    let screen = preview(body, &DEFAULT, "End");
    let (row, col) = at(&screen, "Add payment details");
    assert!(
        !pane(&screen).iter().any(|r| r.contains('╭')),
        "{}",
        screen.text()
    );
    assert!(
        matches!(bg(&screen, row, col), Color::Rgb(..)),
        "{:?} {}",
        screen.cell(row, col).unwrap().style(),
        screen.text()
    );
    assert_eq!(at(&screen, "End").0 - at(&screen, "Above").0, 4);
}

// A flex row stretches a button to the height of the words beside it, and
// each row more was a row of fill under the label.
#[test]
fn a_button_in_a_flex_row_is_one_row_high() {
    let body = page("a-button-in-a-flex-row-is-one-row-high");
    let screen = preview(body, &DEFAULT, "Order summary");
    let (row, _) = at(&screen, "or  ");
    for label in ["Open the order", "Go to the shop"] {
        assert_eq!(at(&screen, label).0, row, "{}", screen.text());
        assert_one_row(&screen, label);
    }
}

// A cell is as high as its row, whatever its button asks for.
#[test]
fn a_button_cell_beside_higher_text_is_one_row_high() {
    let body = page("a-button-cell-beside-higher-text-is-one-row-high");
    let screen = preview(body, &DEFAULT, "End");
    assert_one_row(&screen, "Track it");
    assert_eq!(at(&screen, "Three").0 - at(&screen, "One").0, 2);
}

// The rows cut take what lies behind the button, not the fill of the cell
// beside it, and a square cell round a rounded link is cut as any other.
#[test]
fn a_rounded_button_in_a_square_cell_is_one_row_high() {
    let body = page("a-rounded-button-in-a-square-cell-is-one-row-high");
    let screen = preview(body, &DEFAULT, "End");
    assert_one_row(&screen, "Track it");
}

/// The fill behind `label` shows on its row and on neither beside it.
fn assert_one_row(screen: &Screen, label: &str) {
    let (row, col) = at(screen, label);
    assert!(matches!(bg(screen, row, col), Color::Rgb(..)), "{label}");
    for r in [row - 1, row + 1] {
        assert_eq!(bg(screen, r, col), Color::Default, "{}", screen.text());
    }
}
