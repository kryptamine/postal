//! The text of HTML mail in the rendered View: how it is aligned, and the
//! roles its colours are reduced to.

use crate::support;

use support::rendered::{DEFAULT, at, bg, dim, fg, html, page, pane, preview};
use termlens::Color;

// Justified, one-cell glyphs are padded with whole cells, which tears
// holes in a narrow column.
#[test]
fn justified_text_is_set_left() {
    let body = page("justified-text-is-set-left");
    let screen = preview(body, &DEFAULT, "today");
    let rows = pane(&screen);
    assert!(
        !rows.iter().any(|r| r.trim().contains("  ")),
        "{}",
        rows.join("\n")
    );
}

// A centred paragraph starts every line somewhere else. Three wrapped
// lines are one; a title of two stays centred, and so do lines the mail
// broke itself.
#[test]
fn a_centred_paragraph_is_set_left() {
    let words = "A long paragraph of the mail that wraps onto three lines of the pane \
                 at the least, since it holds a good deal more words than one row of \
                 seventy-four cells can ever take in, and ends here.";
    let body = html(&format!(
        "<div style=\"text-align:center\"><h1>Short title</h1><p>{words}</p>\
         <p>First<br>Second<br>Third</p></div>"
    ));
    let screen = preview(body, &DEFAULT, "ends here");
    let rows = pane(&screen);
    let indent = |text: &str| {
        let row = rows.iter().find(|r| r.contains(text)).unwrap();
        row.len() - row.trim_start().len()
    };

    assert!(indent("Short title") > 20, "{}", rows.join("\n"));
    assert!(indent("Second") > 20, "{}", rows.join("\n"));
    assert_eq!(indent("A long paragraph"), indent("ends here"));
}

// Centred, a list item's words stand far from the marker that names them
// an item.
#[test]
fn a_centred_list_item_is_set_left() {
    let body = page("a-centred-list-item-is-set-left");
    let screen = preview(body, &DEFAULT, "Vote for ideas");
    let rows = pane(&screen);
    assert!(
        rows.iter().any(|r| r.contains("• Vote for ideas")),
        "{}",
        rows.join("\n")
    );
}

// The footer is the same in every mail and is read in none: from the block
// with the unsubscribe link on it is muted, its colours and fills gone,
// and the body above keeps its own.
#[test]
fn the_footer_is_muted() {
    let body = page("the-footer-is-muted");
    let screen = preview(body, &DEFAULT, "Sent by a robot");
    assert!(!dim(&screen, "Your order"), "{}", screen.with_styles());
    for text in ["Acme Ltd", "Stop these emails", "Sent by a robot"] {
        let (row, col) = at(&screen, text);
        assert!(dim(&screen, text), "{text}\n{}", screen.with_styles());
        assert_eq!(fg(&screen, row, col), Color::Default, "{text}");
        assert_eq!(bg(&screen, row, col), Color::Default, "{text}");
    }
}

// A copyright line far above the end is part of what the mail says.
#[test]
fn a_copyright_line_in_the_body_is_not_the_footer() {
    let lines = "<p>More of the body.</p>".repeat(20);
    let body = html(&format!(
        "<p>© 2024 Acme, quoted here.</p>{lines}<p>The end.</p>"
    ));
    let screen = preview(body, &DEFAULT, "© 2024 Acme");
    assert!(!dim(&screen, "© 2024 Acme"), "{}", screen.with_styles());
}

// Mail sets its secondary text in any grey it likes; here each is the one
// muted style, and the mail's ordinary text is the terminal's own.
#[test]
fn text_greyer_than_the_ordinary_is_muted() {
    let body = page("text-greyer-than-the-ordinary-is-muted");
    let screen = preview(body, &DEFAULT, "Paid on");
    let (row, col) = at(&screen, "Receipt");
    assert_eq!(fg(&screen, row, col), Color::Default);
    assert!(!dim(&screen, "Receipt"));
    for text in ["Invoice number", "Paid on"] {
        let (row, col) = at(&screen, text);
        assert!(dim(&screen, text), "{}", screen.with_styles());
        assert_eq!(fg(&screen, row, col), Color::Default);
    }
}

// A mail set whole in a mid grey means it as its ordinary text: muted, the
// whole body would be hard to read.
#[test]
fn a_mail_set_in_grey_is_not_muted() {
    let body = page("a-mail-set-in-grey-is-not-muted");
    let screen = preview(body, &DEFAULT, "A lighter note");
    assert!(!dim(&screen, "The whole body"), "{}", screen.with_styles());
    assert!(dim(&screen, "A lighter note"), "{}", screen.with_styles());
}

// A mail's links, titles and prices come in shades of its one colour, and
// each drew in its own. A colour of another hue means something else.
#[test]
fn shades_of_one_colour_are_one_colour() {
    let body = page("shades-of-one-colour-are-one-colour");
    let screen = preview(body, &DEFAULT, "overdue");
    let colour = |text: &str| {
        let (row, col) = at(&screen, text);
        fg(&screen, row, col)
    };

    assert!(matches!(colour("A title"), Color::Rgb(..)));
    assert_eq!(colour("A lighter blue"), colour("A title"));
    assert_ne!(colour("An overdue"), colour("A title"));
}

// A list built of table rows, a bullet in one cell and the item in the
// next, took the centring of the cell round it: each item stood half a
// pane from its bullet.
#[test]
fn a_centred_item_beside_a_bullet_cell_is_set_left() {
    let body = page("a-centred-item-beside-a-bullet-cell-is-set-left");
    let screen = preview(body, &DEFAULT, "Antalya");
    let (row, bullet) = at(&screen, "•");
    let (item_row, item) = at(&screen, "Antalya");
    assert_eq!(row, item_row, "{}", screen.text());
    assert!(item - bullet <= 4, "{}", screen.text());
}

// A floated cell is a block to a browser, which litehtml laid over the
// first glyph of its row: it stays a cell, a column off the one before.
#[test]
fn a_floated_cell_stays_a_cell() {
    let body = page("a-floated-cell-stays-a-cell");
    let screen = preview(body, &DEFAULT, "7 km");
    assert!(screen.contains("Distance 7 km"), "{}", screen.text());
}

// The space between two floated tables was drawn over the first letter
// of the first: `Crypto is high risk` read `rypto`.
#[test]
fn a_space_between_two_floats_hides_no_letter() {
    let float = |side: &str, width: u16, text: &str| {
        format!(
            "<table align=\"{side}\" width=\"100%\" style=\"float:{side};width:100%;\
             max-width:{width}px\"><tr><td><p style=\"margin:0\">{text}</p></td></tr></table>"
        )
    };

    let body = html(&format!(
        "<table width=\"600\"><tr><td style=\"padding:8px 35px\">\n{}\n{}\n</td></tr></table>",
        float(
            "left",
            341,
            "Crypto is high risk. Its value can go up or down and you could lose some or \
             all of the money you put in."
        ),
        float("right", 144, "Amsterdam")
    ));
    let screen = preview(body, &DEFAULT, "Amsterdam");
    let rows = pane(&screen);
    assert!(
        rows.iter().any(|r| r.contains("Crypto is high risk")),
        "{}",
        rows.join("\n")
    );
}

// A line is one row: `line-height: 1.5 !important` beat the layout's own
// rule and put a blank row between the lines of a title.
#[test]
fn an_important_line_height_keeps_lines_together() {
    let body = page("an-important-line-height-keeps-lines-together");
    let screen = preview(body, &DEFAULT, "Next");
    // Three lines, and no blank row between them.
    let (first, last) = (at(&screen, "One").0, at(&screen, "twelve").0);
    assert_eq!(last - first, 2, "{}", screen.text());
}

// Blink sets a table's text left under `<td align=center>`, as a receipt's
// rows read; what a style centres stays centred, as does a block's text.
#[test]
fn a_table_under_an_align_attribute_is_set_left() {
    let body = page("a-table-under-an-align-attribute-is-set-left");
    let screen = preview(body, &DEFAULT, "Centred block");
    let total = at(&screen, "Total due").1;
    assert!(
        at(&screen, "Centred by its style").1 > total + 10,
        "{}",
        screen.text()
    );
    assert!(
        at(&screen, "Centred block").1 > total + 10,
        "{}",
        screen.text()
    );
}

// `align=center` on a row, or further up, centres the narrow card a cell
// holds, as in Blink: a security alert's card stood at the pane's left.
#[test]
fn a_narrow_table_under_an_align_attribute_stands_centred() {
    let body = page("a-narrow-table-under-an-align-attribute-stands-centred");
    let screen = preview(body, &DEFAULT, "Card");
    assert!(
        at(&screen, "Card").1 > at(&screen, "Edge").1 + 20,
        "{}",
        screen.text()
    );
}

// Legal lines set small under the body read as its footer; small text
// above the body's last words is a caption and reads as the body.
#[test]
fn the_small_print_under_the_body_is_muted() {
    let body = page("the-small-print-under-the-body-is-muted");
    let screen = preview(body, &DEFAULT, "Registered");
    assert!(dim(&screen, "Registered office"), "{}", screen.text());
    assert!(!dim(&screen, "A caption"), "{}", screen.text());
    assert!(!dim(&screen, "The third"), "{}", screen.text());
}

// Mobile styles reorder stacked cells as table groups; litehtml drew the
// words of such a cell over each other, and a section of the mail was lost.
#[test]
fn a_cell_shown_as_a_table_group_keeps_its_words() {
    let body = page("a-cell-shown-as-a-table-group-keeps-its-words");
    let screen = preview(body, &DEFAULT, "Side");
    let rows = pane(&screen);
    for words in [
        "Supercharge your skills",
        "Achieve your goals with tailored trainings.",
    ] {
        assert!(
            rows.iter().any(|r| r.contains(words)),
            "{}",
            rows.join("\n")
        );
    }
}

// Two cells of words side by side are set apart: in 600 px the table
// spread them, in the pane `Support` met `Unsubscribe`.
#[test]
fn the_words_of_two_cells_are_set_apart() {
    let body = page("the-words-of-two-cells-are-set-apart");
    let screen = preview(body, &DEFAULT, "Unsubscribe");
    assert!(screen.contains("Support Unsubscribe"), "{}", screen.text());
}

// A legend's colour set as a cell of its own took the padding into its
// fill, and a name before it got none: both names stand a column off.
#[test]
fn a_cell_that_is_a_swatch_is_set_off_the_names_beside_it() {
    let body = page("a-cell-that-is-a-swatch-is-set-off-the-names-beside-it");
    let screen = preview(body, &DEFAULT, "3 errors");
    let (row, col) = at(&screen, "eris-api");
    let filled: Vec<bool> = (col + 8..col + 12)
        .map(|c| matches!(bg(&screen, row, c), Color::Rgb(..)))
        .collect();
    assert_eq!(filled, [false, true, true, false], "{}", screen.text());
    assert_eq!(at(&screen, "3 errors").1, col + 12, "{}", screen.text());
}

// A spacer cell sets two tables apart by its height alone: litehtml read
// only the row's own, and the lines of a receipt ran together.
#[test]
fn a_spacer_cell_keeps_its_row() {
    let body = page("a-spacer-cell-keeps-its-row");
    let screen = preview(body, &DEFAULT, "Paid");
    let (total, paid) = (at(&screen, "Total").0, at(&screen, "Paid").0);
    assert_eq!(paid - total, 2, "{}", screen.text());
}

// Cents set in `<sup>` read as part of the price: `5846 €` for 58.46.
#[test]
fn the_digits_of_a_sup_are_raised() {
    let body = page("the-digits-of-a-sup-are-raised");
    let screen = preview(body, &DEFAULT, "Price");
    assert!(screen.contains("Price 58⁴⁶ €"), "{}", screen.text());
    assert!(screen.contains("14¹⁷ €"), "{}", screen.text());
}

// Every glyph is one cell, so a title differs from the body only by its
// style: a heading the mail set in no colour of its own takes Postal's.
#[test]
fn a_heading_takes_the_title_style() {
    let body = page("a-heading-takes-the-title-style");
    let screen = preview(body, &DEFAULT, "Body text");
    let (row, col) = at(&screen, "Your market");
    assert_eq!(
        fg(&screen, row, col),
        Color::Indexed(4),
        "{}",
        screen.text()
    );
    let (row, col) = at(&screen, "Body text");
    assert_eq!(fg(&screen, row, col), Color::Default, "{}", screen.text());
}

// A run of spaces is one litehtml element: outside `pre` it still reads as
// one space, inside it keeps every space and line.
#[test]
fn a_run_of_spaces_keeps_its_width_only_in_pre() {
    let body = page("a-run-of-spaces-keeps-its-width-only-in-pre");
    let screen = preview(body, &DEFAULT, "indented");
    assert!(screen.contains("Flowing words"), "{}", screen.text());
    assert!(screen.contains("Set    apart"), "{}", screen.text());
    let (apart, indented) = (at(&screen, "Set").1, at(&screen, "indented").1);
    assert_eq!(indented - apart, 4, "{}", screen.text());
}

// Hidden preheaders never draw and never keep the sender logo right after them.
#[test]
fn hidden_preheaders_stay_hidden_and_do_not_keep_the_logo() {
    let body = page("hidden-preheaders-stay-hidden-and-do-not-keep-the-logo");
    let screen = preview(body, &DEFAULT, "Visible body");
    let rows = pane(&screen).join("\n");
    for absent in [
        "Secret preheader",
        "Hidden attr",
        "Template text",
        "No script",
        "Acme",
    ] {
        assert!(!rows.contains(absent), "{absent} in\n{rows}");
    }
}

// Translucent grey text blends onto the white page so secondary copy reads muted.
#[test]
fn translucent_text_blends_with_the_page() {
    let body = page("translucent-text-blends-with-the-page");
    let screen = preview(body, &DEFAULT, "Secondary note");
    assert!(!dim(&screen, "Main body"), "{}", screen.with_styles());
    assert!(dim(&screen, "Secondary note"), "{}", screen.with_styles());
}

// Struck text stays crossed out and code takes Postal's code colour.
#[test]
fn strikethrough_and_code_keep_their_marks() {
    let body = page("strikethrough-and-code-keep-their-marks");
    let screen = preview(body, &DEFAULT, "verify");
    let (row, col) = at(&screen, "$99");
    assert!(screen.cell(row, col).unwrap().style().strikethrough);
    let (row, col) = at(&screen, "$49");
    assert!(!screen.cell(row, col).unwrap().style().strikethrough);
    let (row, col) = at(&screen, "cargo");
    assert_eq!(
        fg(&screen, row, col),
        Color::Indexed(3),
        "{}",
        screen.text()
    );
}

// A word a part of a cell off was marked a cell to the right of its glyphs.
#[test]
fn a_link_in_a_column_of_a_broken_width_is_underlined_whole() {
    let cell = "<td align=\"center\">Read <a href=\"https://a.example/\">the guide</a> now</td>";
    let body = html(&format!(
        "<table width=\"100%\"><tr><td width=\"17%\">Plan</td>{cell}{cell}</tr></table>"
    ));
    let screen = preview(body, &DEFAULT, "Plan");
    let (row, first) = at(&screen, "Plan");
    let glyphs: Vec<char> = screen.row_text(row).chars().collect();
    let underlined: String = (first..118)
        .filter(|&col| screen.cell(row, col).unwrap().style().underline)
        .map(|col| glyphs[usize::from(col)])
        .collect();
    assert_eq!(underlined, "the guidethe guide", "{}", screen.with_styles());
}

// Inline links styled in plain ink without CSS underline still read as
// clickable, while multi-line clickable cards and footers stay clean.
#[test]
fn unstyled_body_links_are_underlined() {
    let body = page("unstyled-body-links-are-underlined");
    let screen = preview(body, &DEFAULT, "Unsubscribe");
    let (row, col) = at(&screen, "full story");
    assert!(screen.cell(row, col).unwrap().style().underline);
    assert!(screen.cell(row, col + 4).unwrap().style().underline);
    let (row, col) = at(&screen, "Read");
    assert!(!screen.cell(row, col).unwrap().style().underline);
    for card_text in ["Senior Engineer", "Acme Corp", "Easy Apply"] {
        let (row, col) = at(&screen, card_text);
        assert!(
            !screen.cell(row, col).unwrap().style().underline,
            "{card_text} was underlined\n{}",
            screen.with_styles()
        );
    }

    // The footer stays muted without noisy underlines.
    let (row, col) = at(&screen, "Unsubscribe");
    assert!(dim(&screen, "Unsubscribe"));
    assert!(!screen.cell(row, col).unwrap().style().underline);
}

// Russian footers mute like English ones.
#[test]
fn a_russian_footer_is_muted() {
    let body = page("a-russian-footer-is-muted");
    let screen = preview(body, &DEFAULT, "Отписаться");
    assert!(!dim(&screen, "Привет"), "{}", screen.with_styles());
    assert!(dim(&screen, "Отписаться"), "{}", screen.with_styles());
}

// Non-ASCII case transforms map Cyrillic and capitalize words.
#[test]
fn cyrillic_text_transform_changes_case() {
    let body = page("cyrillic-text-transform-changes-case");
    let screen = preview(body, &DEFAULT, "Добрый");
    assert!(screen.contains("ПРИВЕТ ЁЖИК"), "{}", screen.text());
    assert!(screen.contains("Добрый День"), "{}", screen.text());
}

// BMP emoji, skin tones and variation selectors measure as two cells so
// columns after them line up.
#[test]
fn wide_bmp_emoji_and_skin_tones_keep_alignment() {
    let body = page("wide-bmp-emoji-and-skin-tones-keep-alignment");
    let screen = preview(body, &DEFAULT, "Wave");
    let col_of = |word: &str| {
        let first = word.chars().next().unwrap();
        let (row, _) = at(&screen, word);
        (44..118)
            .find(|&c| {
                screen
                    .cell(row, c)
                    .is_some_and(|cell| cell.contents().starts_with(first))
            })
            .unwrap()
    };

    let done = col_of("Done");
    assert_eq!(done, col_of("Warn"), "{}", screen.text());
    assert_eq!(done, col_of("Wave"), "{}", screen.text());
}

// Marks set over or under a letter took a column each, so the border at the
// right of a Thai receipt stood off by as many columns as its row had marks.
#[test]
fn marks_over_letters_take_no_column() {
    let body = page("marks-over-letters-take-no-column");
    let screen = preview(body, &DEFAULT, "End");
    let (first, last) = (at(&screen, "Plain row").0, at(&screen, "End").0);
    let sides = |row| -> Vec<u16> {
        (44..118)
            .filter(|&c| {
                screen
                    .cell(row, c)
                    .is_some_and(|cell| cell.contents() == "│")
            })
            .collect()
    };

    assert_eq!(sides(first).len(), 2, "{}", screen.text());
    for row in first..=last {
        assert_eq!(sides(row), sides(first), "{}", screen.text());
    }
}

// A cluster of three cells that does not fit before the pane's edge, and one
// another box lies over: the first went missing from a mail said to fit, the
// second stayed whole under the words over it and pushed its row out.
#[test]
fn a_glyph_wider_than_two_cells_is_kept_or_covered_whole() {
    let body = html(&format!(
        "<pre>{}न्दी</pre><div style=\"position:relative\">স্ত্রীabc\
         <span style=\"position:absolute;left:16px;top:0\">Z</span></div><p>End</p>",
        "x".repeat(71)
    ));
    let screen = preview(body, &DEFAULT, "End");
    let shown = pane(&screen).join("\n");
    assert!(shown.contains("न्दी"), "{shown}");
    assert!(shown.contains('Z') && !shown.contains("স্ত্রী"), "{shown}");
}

// A count's nowrap span beside a spacer cell of `width=100%` broke anyway:
// a forum digest read `102` over a lone `comments` on every card.
#[test]
fn a_nowrap_span_in_a_squeezed_cell_stays_on_one_line() {
    let body = html(
        "<table width=\"100%\"><tr><td>15</td><td width=\"100%\"> </td><td align=\"right\">\
         <span style=\"white-space:nowrap\">102 comments</span></td></tr></table><p>End</p>",
    );
    let screen = preview(body, &DEFAULT, "End");
    assert!(
        pane(&screen).iter().any(|r| r.contains("102 comments")),
        "{}",
        screen.text()
    );
}

// A cell is wider than the mail's glyphs, so a box sized to its words in
// px is short of them, and its last letter went under the next box's:
// `Справка и поддержк0+`.
#[test]
fn a_box_narrower_than_its_words_keeps_them_off_the_next() {
    let body = html(
        "<div style=\"font-size:0\"><div style=\"display:inline-block;width:147px;\
         font-size:12px\"><a href=\"https://help.example/\">Help&nbsp;and&nbsp;support&nbsp;desk\
         </a></div><div style=\"display:inline-block;width:20px;font-size:12px\">0+</div></div>\
         <p>End</p>",
    );
    let screen = preview(body, &DEFAULT, "End");
    assert!(
        pane(&screen)
            .iter()
            .any(|r| r.contains("Help and support desk 0+")),
        "{}",
        screen.text()
    );
}

// A mail's shades of one colour are one accent, in the shade it uses most,
// a red either side of 0° too; shades of two colours stay apart.
#[test]
fn shades_of_one_colour_read_as_one() {
    let body = page("shades-of-one-colour-read-as-one");
    let screen = preview(body, &DEFAULT, "Dusk");
    let ink = |text| {
        let (row, col) = at(&screen, text);
        fg(&screen, row, col)
    };

    for (most, other) in [("Rose", "Ember"), ("Grass", "Mint"), ("Lake", "Dusk")] {
        assert_eq!(ink(other), ink(most), "{other}\n{}", screen.with_styles());
    }

    assert_ne!(ink("Rose"), ink("Grass"), "{}", screen.with_styles());
    assert_ne!(ink("Grass"), ink("Lake"), "{}", screen.with_styles());
}

// White is the ink of a control's fill, not of a section's: coloured text
// on a fill left in place keeps its colour.
#[test]
fn coloured_text_on_a_kept_fill_keeps_its_colour() {
    let body = page("coloured-text-on-a-kept-fill-keeps-its-colour");
    let screen = preview(body, &DEFAULT, "Short bar");
    let (row, col) = at(&screen, "Long bar");
    assert!(matches!(bg(&screen, row, col), Color::Rgb(..)));
    assert_ne!(
        fg(&screen, row, col),
        Color::Rgb(255, 255, 255),
        "{}",
        screen.with_styles()
    );
}

// A link in a colour of its own already stands out from the prose: only
// one in plain ink is underlined.
#[test]
fn a_coloured_link_in_prose_is_not_underlined() {
    let body = page("a-coloured-link-in-prose-is-not-underlined");
    let screen = preview(body, &DEFAULT, "now");
    let (row, col) = at(&screen, "blue link");
    assert!(
        !screen.cell(row, col).unwrap().style().underline,
        "{}",
        screen.with_styles()
    );
}

// A wide glyph's second cell is no glyph of its own: a plain link of wide
// characters in prose is underlined like any other.
#[test]
fn a_link_of_wide_characters_in_prose_is_underlined() {
    let body = page("a-link-of-wide-characters-in-prose-is-underlined");
    let screen = preview(body, &DEFAULT, "today");
    let (row, col) = at(&screen, "日本語");
    assert!(
        screen.cell(row, col).unwrap().style().underline,
        "{}",
        screen.with_styles()
    );
}

// Only a band of colour is drawn once for two like rows; two like lines of
// text are both the mail's.
#[test]
fn two_like_lines_in_a_row_both_show() {
    let body = page("two-like-lines-in-a-row-both-show");
    let screen = preview(body, &DEFAULT, "The end");
    let rows = pane(&screen);
    let same = rows.iter().filter(|r| r.contains("Same line")).count();
    assert_eq!(same, 2, "{}", rows.join("\n"));
}

// A line that just fits beside a float ended at the float's first glyph:
// an event's time met its id. One-letter words fit the line to the cell.
#[test]
fn a_float_stands_off_the_text_beside_it() {
    let body = page("a-float-stands-off-the-text-beside-it");
    let screen = preview(body, &DEFAULT, "End");
    let rows = pane(&screen).join("\n");
    assert!(rows.contains("a  ID: 23cc4"), "{rows}");
}

// litehtml draws no border of a row in a table laid out with separate
// borders, as Postal lays out every one.
#[test]
fn a_collapsed_row_draws_its_rule_under_itself() {
    let body = page("a-collapsed-row-draws-its-rule-under-itself");
    let screen = preview(body, &DEFAULT, "Second row");
    let (first, col) = at(&screen, "First row");
    let (second, _) = at(&screen, "Second row");
    assert_eq!(second, first + 2, "{}", screen.text());
    assert_eq!(screen.cell(first + 1, col).unwrap().contents(), "─");
}

// Drawn over each other, `Upper line` and `Lower line` read `Lowerrline`.
#[test]
fn lines_aligned_to_the_top_stay_apart() {
    let body = page("lines-aligned-to-the-top-stay-apart");
    let screen = preview(body, &DEFAULT, "Lower line");
    assert_eq!(at(&screen, "Upper line").0 + 1, at(&screen, "Lower line").0);
}

// A share of a page in pixels is a few cells: a table that holds to it, or
// a word that may break anywhere, came out as columns of letters.
#[test]
fn a_table_of_fixed_layout_keeps_its_words_whole() {
    let body = page("a-table-of-fixed-layout-keeps-its-words-whole");
    let screen = preview(body, &DEFAULT, "The end");
    assert!(
        screen.contains("Extraordinary The end"),
        "{}",
        screen.text()
    );
}

// A dotted end hides words that the pane has the rows for.
#[test]
fn a_clipped_line_wraps_rather_than_ends_in_dots() {
    let body = page("a-clipped-line-wraps-rather-than-ends-in-dots");
    let screen = preview(body, &DEFAULT, "runs again");
    assert!(screen.contains("The server stopped"), "{}", screen.text());
}

// The end of a sentence after a link, or a bracket before one, starts no
// line of its own.
#[test]
fn punctuation_stays_on_the_word_beside_it() {
    let filler = "word ".repeat(13);
    let body = html(&format!(
        "<p>{filler}<b>goodbye</b>.</p><p>{filler}Name &lt;<a href=\"mailto:a@b.example\">a@b.example</a>&gt;</p>"
    ));
    let screen = preview(body, &DEFAULT, "a@b.example");
    assert!(screen.contains("goodbye."), "{}", screen.text());
    assert!(screen.contains("<a@b.example>"), "{}", screen.text());
}

// The column between two cells comes out of such a width already.
#[test]
fn a_wide_enough_border_box_cell_keeps_its_words() {
    let body = page("a-wide-enough-border-box-cell-keeps-its-words");
    let screen = preview(body, &DEFAULT, "Date paid");
    assert!(screen.contains("Amount due Date paid"), "{}", screen.text());
}

// A row's rule is drawn by its cells: one the row kept as well hid that of
// the next row's cells, or doubled it.
#[test]
fn a_row_rule_shows_once_however_the_rows_are_made() {
    let body = page("a-row-rule-shows-once-however-the-rows-are-made");
    let screen = preview(body, &DEFAULT, "Green three");
    for colour in ["Red", "Blue", "Green"] {
        let (one, col) = at(&screen, &format!("{colour} one"));
        let (three, _) = at(&screen, &format!("{colour} three"));
        assert_eq!(three, one + 2, "{}", screen.text());
        assert_eq!(screen.cell(one + 1, col).unwrap().contents(), "─");
    }
}

// Words set right stood beside a picture. With it gone nothing is left of
// them, and they stood alone at the far side of the pane.
#[test]
fn text_set_right_of_a_gone_picture_is_set_left() {
    let body = page("cards-set-right-of-gone-pictures-stand-left-and-apart");
    let screen = preview(body, &DEFAULT, "North park");
    let (_, left) = at(&screen, "Three-room flat");
    assert!(left <= 60, "{}", screen.text());
    for words in ["365 000", "City centre", "419 000", "North park"] {
        assert_eq!(at(&screen, words).1, left, "{}", screen.text());
    }
}

// A price beside its item, however the row is made, the total under them and
// a column beside another stay at the right, and so do words of a script
// that starts there.
#[test]
fn text_set_right_beside_a_cell_stays_right() {
    let body = page("text-set-right-beside-a-cell-stays-right");
    let screen = preview(body, &DEFAULT, "Lone line");
    let lone = at(&screen, "Lone line").1;
    for words in [
        "12.00",
        "Total 12.00",
        "Right block",
        "45.00",
        "13.00",
        "14.00",
        "Paid 14.00",
        "שלום",
    ] {
        assert!(at(&screen, words).1 > lone + 30, "{}", screen.text());
    }
}

// Cards were set apart by the padding of their pictures.
#[test]
fn cards_of_several_rows_stand_apart() {
    let body = page("cards-set-right-of-gone-pictures-stand-left-and-apart");
    let screen = preview(body, &DEFAULT, "North park");
    let rows = pane(&screen);
    let second = usize::from(at(&screen, "419 000").0) - 4;
    assert!(rows[second - 1].contains("Three-room flat"));
    assert_eq!(rows[second - 2].trim(), "", "{}", screen.text());
    assert!(rows[second - 3].contains("See more"), "{}", screen.text());
}

// Two blocks of one shape and two rows each are cards; lines of one row are
// not.
#[test]
fn blocks_of_one_shape_stand_apart() {
    let body = page("blocks-of-one-shape-stand-apart");
    let screen = preview(body, &DEFAULT, "Line two");
    let row = |text| at(&screen, text).0;
    assert_eq!(row("Second flat"), row("365 000") + 2, "{}", screen.text());
    assert_eq!(row("Line one"), row("419 000") + 1, "{}", screen.text());
    assert_eq!(row("Line two"), row("Line one") + 1);
}

// Half a row of padding over and under each item made every other row of a
// receipt blank.
#[test]
fn rows_of_one_line_stand_together() {
    let body = page("rows-of-one-line-stand-together");
    let screen = preview(body, &DEFAULT, "4.50");
    let first = at(&screen, "Blue mug").0;
    assert_eq!(at(&screen, "Notebook").0, first + 1, "{}", screen.text());
    assert_eq!(at(&screen, "Pen × 3").0, first + 2, "{}", screen.text());
    assert_eq!(first, at(&screen, "Order summary").0 + 2);
}

// Stripes part their rows, and the rows of a table with one column are the
// paragraphs of a mail.
#[test]
fn rows_ruled_or_filled_keep_their_padding() {
    let body = page("rows-ruled-or-filled-keep-their-padding");
    let screen = preview(body, &DEFAULT, "Thank you");
    let row = |text| at(&screen, text).0;
    assert!(row("Striped two") > row("Striped one") + 1);
    assert_eq!(row("Your order"), row("Hello Ann") + 2, "{}", screen.text());
}

// A value stands right under its label, and the gap is between the pairs.
#[test]
fn rows_spaced_in_pairs_keep_their_gaps() {
    let body = page("rows-spaced-in-pairs-keep-their-gaps");
    let screen = preview(body, &DEFAULT, "End");
    let row = |text| at(&screen, text).0;
    assert_eq!(row("MD-1"), row("Invoice number") + 1);
    assert_eq!(row("Customer number"), row("MD-1") + 2);
}

// A rule parts its rows with their padding, and code has the lines its
// author gave it.
#[test]
fn code_and_ruled_rows_keep_their_gaps() {
    let body = page("code-and-ruled-rows-keep-their-gaps");
    let screen = preview(body, &DEFAULT, "// two");
    let row = |text| at(&screen, text).0;
    assert!(row("Ruled three") > row("Ruled two") + 2);
    assert_eq!(row("fn two()"), row("fn one()") + 2, "{}", screen.text());
}

// The dated header has two columns; the cards under it still have one each.
#[test]
fn cards_under_a_header_of_two_columns_are_set_left() {
    let body = page("cards-under-a-header-of-two-columns-are-set-left");
    let screen = preview(body, &DEFAULT, "419 000");
    let left = at(&screen, "Shop name").1;
    assert!(at(&screen, "24 Dec").1 > left + 40, "{}", screen.text());
    assert_eq!(at(&screen, "365 000").1, left, "{}", screen.text());
    assert_eq!(at(&screen, "419 000").1, left, "{}", screen.text());
}

// The blank row between two cards in fills of their own is of neither.
#[test]
fn cards_in_two_fills_stand_apart_on_the_page() {
    let body = page("cards-in-two-fills-stand-apart-on-the-page");
    let screen = preview(body, &DEFAULT, "419 000");
    let (row, col) = at(&screen, "Second flat");
    assert_eq!(bg(&screen, row - 1, col), Color::Default);
    assert_eq!(row, at(&screen, "365 000").0 + 2, "{}", screen.text());
}

#[test]
fn a_list_closes_up_under_its_header() {
    let body = page("a-list-closes-up-under-its-header");
    let screen = preview(body, &DEFAULT, "End");
    let head = at(&screen, "Item").0;
    assert_eq!(at(&screen, "Blue mug").0, head + 1, "{}", screen.text());
    assert_eq!(at(&screen, "Pen").0, head + 3, "{}", screen.text());
}

// An order's address is a block of its own, as in a browser: its name stood
// against the title over it.
#[test]
fn an_address_stands_under_its_title() {
    let body = page("an-address-stands-under-its-title");
    let screen = preview(body, &DEFAULT, "Springfield");
    let (title, left) = at(&screen, "Shipping address");
    assert_eq!(
        at(&screen, "Ann Lee"),
        (title + 1, left),
        "{}",
        screen.text()
    );
}

// What makes it a block is weaker than the mail's own styles.
#[test]
fn an_address_the_mail_hides_stays_hidden() {
    let body = page("an-address-the-mail-hides-stays-hidden");
    let screen = preview(body, &DEFAULT, "End");
    let rows = pane(&screen).join("\n");
    assert!(!rows.contains("Hidden lane"), "{rows}");
    assert_eq!(
        at(&screen, "Ann Lee").0,
        at(&screen, "Sent by").0,
        "{}",
        screen.text()
    );
}

// No colour is far from a mid tone, so white on it is as plain as ink gets.
#[test]
fn white_text_on_a_mid_tone_section_is_ink() {
    let body = page("white-text-on-a-mid-tone-section-is-ink");
    let screen = preview(body, &DEFAULT, "Body text");
    assert!(
        !dim(&screen, "The year in review"),
        "{}",
        screen.with_styles()
    );
}

#[test]
fn a_light_grey_on_a_mid_tone_section_is_muted() {
    let body = page("a-light-grey-on-a-mid-tone-section-is-muted");
    let screen = preview(body, &DEFAULT, "Body text");
    assert!(!dim(&screen, "The year"), "{}", screen.with_styles());
    assert!(dim(&screen, "Sent on"), "{}", screen.with_styles());
}

// Text in nearly the colour of its fill is hidden, not a headline.
#[test]
fn white_text_on_a_nearly_white_fill_is_no_ink() {
    let body = html(
        "<p>Body text of the mail in its ordinary ink.</p>\
         <div style=\"background:#f5f5f5;color:#ffffff\">Barely there</div>",
    );
    let screen = preview(body, &DEFAULT, "Barely there");
    assert!(dim(&screen, "Barely there"), "{}", screen.with_styles());
}
