//! Section fills in the rendered View of HTML mail, drawn as frames in
//! their colour.

use crate::support;

use support::rendered::{
    DEFAULT, Run, at, bg, fg, frames, html, page, pane, preview, quit, started,
};
use termlens::{Color, Screen};

// A slab of the mail's colour had its text moved against it, differently on
// a light and a dark terminal: a section shows as a frame in its colour, with
// its text on the terminal's own background. A small control keeps its fill.
#[test]
fn a_section_fill_becomes_a_frame_in_its_colour() {
    let body = page("a-section-fill-becomes-a-frame-in-its-colour");
    let screen = preview(body, &DEFAULT, "Go");
    let (row, col) = at(&screen, "Banner");
    assert_eq!(bg(&screen, row, col), Color::Default);
    let corner = screen.row_text(row - 1).chars().position(|c| c == '┌');
    let corner = u16::try_from(corner.expect("a frame")).unwrap();
    assert!(matches!(fg(&screen, row - 1, corner), Color::Rgb(..)));
    assert!(screen.row_text(row + 1).contains('└'), "{}", screen.text());
    let (row, col) = at(&screen, "Go");
    assert!(matches!(bg(&screen, row, col), Color::Rgb(..)));
}

// A frame drawn through a section's first and last lines would cut their
// words: with text on its edge, the edge moves out into the blank row there.
#[test]
fn a_frame_steps_off_text_on_the_edge_of_its_section() {
    let body = page("a-frame-steps-off-text-on-the-edge-of-its-section");
    let screen = preview(body, &DEFAULT, "Below");
    let (row, _) = at(&screen, "First line");
    let corner = screen.row_text(row - 1).chars().position(|c| c == '┌');
    let corner = u16::try_from(corner.expect("a frame")).unwrap();
    // The moved edge keeps the fill's colour, on cells that never had it.
    assert!(matches!(fg(&screen, row - 1, corner), Color::Rgb(..)));
    assert!(screen.row_text(row + 3).contains('└'), "{}", screen.text());
    for line in ["First line", "Second line", "Third line"] {
        assert!(screen.contains(line), "{}", screen.text());
    }
}

// Mail builds one coloured block out of many cells of the same colour; a
// frame for each drew a lattice.
#[test]
fn sections_of_one_colour_that_touch_share_a_frame() {
    let cell = "<td bgcolor=\"#1e50f5\" style=\"color:#fff;padding:32px\">";
    let body = html(&format!(
        "<table width=\"80%\" cellspacing=\"0\" cellpadding=\"0\"><tr>{cell}Left</td>\
         {cell}Right</td></tr><tr>{cell}Under</td>{cell}Last</td></tr></table>"
    ));
    let screen = preview(body, &DEFAULT, "Last");
    assert_eq!(frames(&screen), 1, "{}", screen.text());
}

// The mail's own border already gives the section its shape.
#[test]
fn a_section_with_a_border_of_its_own_gets_no_second_frame() {
    let body = page("a-section-with-a-border-of-its-own-gets-no-second-frame");
    let screen = preview(body, &DEFAULT, "Boxed");
    let (row, col) = at(&screen, "Boxed");
    assert_eq!(bg(&screen, row, col), Color::Default);
    assert_eq!(frames(&screen), 1, "{}", screen.text());
}

// A block as wide as its container spills by its borders, and a table of
// 598 px by a column: the right side of each was past the pane.
#[test]
fn a_box_as_wide_as_the_pane_keeps_its_right_side() {
    for boxed in [
        "<div style=\"border:1px solid #888;width:100%\"><p>Inside</p></div>",
        "<table width=\"598\" style=\"border:1px solid #888\"><tr><td>Inside</td></tr></table>",
    ] {
        let screen = preview(html(&format!("<p>Above</p>{boxed}")), &DEFAULT, "Inside");
        let rows = pane(&screen);
        let corners = |c: char| rows.iter().filter(|r| r.contains(c)).count();
        assert_eq!((corners('┐'), corners('┘')), (1, 1), "{}", rows.join("\n"));
    }
}

// A border round the whole mail only boxed the page, a frame round every
// line of it; a band against it still takes it as its shape.
#[test]
fn a_border_round_the_whole_mail_is_not_drawn() {
    let body = page("a-border-round-the-whole-mail-is-not-drawn");
    let screen = preview(body, &DEFAULT, "Body");
    let (row, col) = at(&screen, "Band");
    assert_eq!(bg(&screen, row, col), Color::Default);
    assert_eq!(frames(&screen), 0, "{}", screen.text());
    // Where the border ran, nothing of it is left, not even its colour.
    let (row, col) = at(&screen, "Body");
    assert_eq!(
        fg(&screen, row, col - 1),
        Color::Default,
        "{}",
        screen.with_styles()
    );
    assert!(
        !pane(&screen).iter().any(|r| r.contains('│')),
        "{}",
        screen.text()
    );
}

// A dark mail is dark all over: its page gives way to the terminal like a
// white one, and a frame round the whole Preview would say nothing.
#[test]
fn a_dark_page_goes_without_a_frame() {
    let body = page("a-dark-page-goes-without-a-frame");
    let screen = preview(body, &DEFAULT, "Four");
    let (row, col) = at(&screen, "One");
    assert_eq!(bg(&screen, row, col), Color::Default);
    assert_eq!(frames(&screen), 0, "{}", screen.text());
}

// The bars of a chart are fills of one colour that touch: a frame round
// their outline drew a staircase with the labels caught in it.
#[test]
fn fills_that_make_no_rectangle_stay_fills() {
    let bar = "background:#1e50f5;color:#fff;height:64px";
    let body = html(&format!(
        "<div style=\"{bar};width:400px\">Long bar</div>\
         <div style=\"{bar};width:200px\">Short bar</div>"
    ));
    let screen = preview(body, &DEFAULT, "Short bar");
    for text in ["Long bar", "Short bar"] {
        let (row, col) = at(&screen, text);
        assert!(matches!(bg(&screen, row, col), Color::Rgb(..)), "{text}");
    }

    assert_eq!(frames(&screen), 0, "{}", screen.text());
}

// A light card on a white page gave way to the terminal with the page, and
// the cards of a mail ran together: one set apart from the page is framed.
#[test]
fn a_light_card_on_the_page_gets_a_frame() {
    let body = page("a-light-card-on-the-page-gets-a-frame");
    let screen = preview(body, &DEFAULT, "More page");
    let (row, col) = at(&screen, "Card");
    assert_eq!(bg(&screen, row, col), Color::Default);
    assert_eq!(frames(&screen), 1, "{}", screen.text());
}

// The page's colour beside a narrower card is the page, whatever its
// shape: framed or filled, the margins boxed nothing but the card.
#[test]
fn the_page_colour_round_a_card_is_the_page() {
    let lines = "<p>One</p><p>Two</p><p>Three</p><p>Four</p><p>Five</p>";
    let body = html(&format!(
        "<table width=\"100%\" bgcolor=\"#002d74\" cellpadding=\"16\"><tr><td>\
         <div style=\"width:320px;margin:0 auto;background:#fff;color:#222\">{lines}</div>\
         </td></tr></table>\
         <table width=\"100%\" bgcolor=\"#1c2b53\" style=\"color:#fff\"><tr><td>\
         {lines}<p>Footer end</p></td></tr></table>"
    ));
    let screen = preview(body, &DEFAULT, "Footer end");
    let (row, _) = at(&screen, "Three");
    assert_eq!(bg(&screen, row, 44), Color::Default, "{}", screen.text());
    // The two bands meet, and share the edge between them.
    assert_eq!(frames(&screen), 1, "{}", screen.text());
    assert!(pane(&screen).iter().any(|row| row.contains('├')));
}

// A cover band whose logo and pictures went stood as one line of title in a
// frame eight rows high; one in a colour the mail's cards share is a card.
#[test]
fn a_cover_band_left_with_its_title_is_a_title() {
    let band = |colour: &str, title: &str| {
        format!(
            "<div style=\"background:{colour};color:#fff;padding:24px\">\
             <img src=\"https://cdn.example/logo.png\" width=\"150\" height=\"25\" alt=\"\">\
             <h1 style=\"margin:22px 0 0\">{title}</h1></div>"
        )
    };
    let body = html(&format!(
        "{}<p>Hi</p>{}<p>Between</p>{}<p>End</p>",
        band("#141418", "Last call"),
        band("#1e50f5", "Card one"),
        band("#1e50f5", "Card two"),
    ));
    let screen = preview(body, &DEFAULT, "End");
    let rows = pane(&screen);
    let row = |text: &str| rows.iter().position(|r| r.contains(text)).unwrap();
    assert!(
        !rows[..row("Hi")].iter().any(|r| r.contains('┌')),
        "{}",
        rows.join("\n")
    );
    assert_eq!(frames(&screen), 2, "{}", rows.join("\n"));
}

// A card pads its text with blank rows, and inside a frame each was a row
// of two bars: the frame sets the card apart without them.
#[test]
fn a_frame_keeps_no_blank_row_inside_its_edges() {
    let body = page("a-frame-keeps-no-blank-row-inside-its-edges");
    let screen = preview(body, &DEFAULT, "More page");
    let (one, _) = at(&screen, "One");
    let (two, _) = at(&screen, "Two");
    assert!(screen.row_text(one - 1).contains('┌'), "{}", screen.text());
    assert!(screen.row_text(two + 1).contains('└'), "{}", screen.text());
    // The blank row the card put between its lines is its own.
    assert_eq!(two - one, 2, "{}", screen.text());
}

// The box of a gone picture and the gutters of a page stood as frames
// round nothing, beside the text or between its blocks.
#[test]
fn a_section_that_shows_nothing_gets_no_frame() {
    let body = page("a-section-that-shows-nothing-gets-no-frame");
    let screen = preview(body, &DEFAULT, "End");
    let (above, _) = at(&screen, "Above");
    let (below, _) = at(&screen, "Below");
    assert_eq!(below - above, 2, "{}", screen.text());
    assert_eq!(frames(&screen), 1, "{}", screen.text());
}

// The card a mail is written on is taller than the screen: its frame was
// two bars down the sides of every line, round the frames of what it holds.
#[test]
fn the_card_a_long_mail_is_written_on_gets_no_frame() {
    let lines = "Line<br>".repeat(26);
    let body = html(&format!(
        "<div style=\"background:#f0f0ff;padding:16px\">{lines}</div><p>Footer end</p>"
    ));
    let screen = preview(body, &DEFAULT, "Line");
    assert_eq!(frames(&screen), 0, "{}", screen.text());
    let (row, col) = at(&screen, "Line");
    assert_eq!(bg(&screen, row, col), Color::Default);
}

// A box the mail rounds has round corners: a card read as a table cell.
#[test]
fn a_rounded_box_has_round_corners() {
    let body = page("a-rounded-box-has-round-corners");
    let screen = preview(body, &DEFAULT, "Below");
    let rows = pane(&screen).join("\n");
    assert_eq!(rows.matches('╭').count(), 2, "{rows}");
    assert_eq!(rows.matches('╯').count(), 2, "{rows}");
    assert!(!rows.contains('┌'), "{rows}");
}

// A horizontal divider inside a bordered card meets its sides as a T-junction
// rather than cutting through them.
#[test]
fn touching_borders_join_at_t_junctions() {
    let body = page("touching-borders-join-at-t-junctions");
    let screen = preview(body, &DEFAULT, "End");
    let rows = pane(&screen).join("\n");
    assert!(rows.contains('├') && rows.contains('┤'), "{rows}");
}

// Dashed and double borders keep their line style rather than all drawing solid.
#[test]
fn dashed_and_double_borders_use_their_own_lines() {
    let body = page("dashed-and-double-borders-use-their-own-lines");
    let screen = preview(body, &DEFAULT, "End");
    let rows = pane(&screen).join("\n");
    assert!(rows.contains("┄┄┄┄"), "{rows}");
    assert!(rows.contains("════"), "{rows}");
}

// Translucent borders blend onto the page rather than drawing at full strength,
// and near-invisible ones drop.
#[test]
fn translucent_borders_blend_with_their_background() {
    let body = page("translucent-borders-blend-with-their-background");
    let screen = preview(body, &DEFAULT, "End");
    let (faint, _) = at(&screen, "Faint");
    let top = screen.row_text(faint - 1);
    let corner = u16::try_from(top.chars().position(|c| c == '┌').unwrap()).unwrap();
    // Blended onto white, rgba(255,0,0,0.1) is a pale grey drawn dim, not red.
    assert_eq!(fg(&screen, faint - 1, corner), Color::Default);
    let (gone, _) = at(&screen, "Gone");
    assert!(
        !screen.row_text(gone + 1).contains('└'),
        "{}",
        screen.text()
    );
}

// A band of colour over a heading, `height: 30px`, stood as two rows of
// fill: rows of nothing set it apart no more than one.
#[test]
fn a_band_of_fill_with_nothing_on_it_is_one_row() {
    let body = html(
        "<p>Above</p><table width=\"300\"><tr><td style=\"background:#8282ff;height:30px;\
         font-size:30px;line-height:30px\">&shy;</td></tr><tr><td><h2>Below</h2></td></tr>\
         </table><p>End</p>",
    );
    let screen = preview(body, &DEFAULT, "End");
    let (above, col) = at(&screen, "Above");
    let (below, _) = at(&screen, "Below");
    let filled = (above + 1..below)
        .filter(|&r| matches!(bg(&screen, r, col + 2), Color::Rgb(..)))
        .count();
    assert_eq!(filled, 1, "{}", screen.text());
}

// A card's bottom rule and the next card's top rule are one thicker line
// in a browser; a job digest drew two rows of rules between its cards.
#[test]
fn two_rules_that_touch_are_one() {
    let card = |name: &str| {
        format!(
            "<tr><td style=\"border-top:1px solid #ededed;border-bottom:1px solid #ededed\">\
             {name}</td></tr>"
        )
    };
    let body = html(&format!(
        "<table width=\"100%\">{}{}</table><div style=\"border-bottom:1px solid #ccc\">Third\
         </div><div style=\"border-top:1px solid #ccc\">Fourth</div><p>End</p>",
        card("First"),
        card("Second")
    ));
    let screen = preview(body, &DEFAULT, "End");
    let rows = pane(&screen);
    let row = |text: &str| rows.iter().position(|r| r.contains(text)).unwrap();
    assert_eq!(row("Second") - row("First"), 2, "{}", rows.join("\n"));
    assert_eq!(row("Fourth") - row("Third"), 2, "{}", rows.join("\n"));
}

/// Whether any cell of the Preview keeps a fill of the mail's.
fn filled(screen: &termlens::Screen) -> bool {
    (4..39).any(|row| (44..118).any(|col| matches!(bg(screen, row, col), Color::Rgb(..))))
}

// A light tint only a few steps from the page is the page: a frame round it
// would box a block the reader sees no edge of.
#[test]
fn a_tint_near_the_page_is_no_card() {
    let body = page("a-tint-near-the-page-is-no-card");
    let screen = preview(body, &DEFAULT, "Page words after");
    assert!(screen.contains("Tinted card"), "{}", screen.text());
    assert_eq!(frames(&screen), 0, "{}", screen.text());
}

// Full width but two thirds of a short mail, a dark band is a section of
// it, not its page.
#[test]
fn a_dark_band_over_most_of_a_short_mail_is_framed() {
    let body = page("a-dark-band-over-most-of-a-short-mail-is-framed");
    let screen = preview(body, &DEFAULT, "White line 5");
    insta::assert_snapshot!(pane(&screen).join("\n"));
}

// Text on all four edges moves each out a cell, and the corners between them
// go along: left behind, each was a notch in the frame.
#[test]
fn a_frame_stays_square_round_text_on_every_edge() {
    let body = page("a-frame-stays-square-round-text-on-every-edge");
    let screen = preview(body, &DEFAULT, "Below");
    insta::assert_snapshot!(pane(&screen).join("\n"));
}

// A fill with a notch is a drawing, whichever side the notch opens on: it
// keeps its colour rather than a frame round a box it does not fill.
#[test]
fn a_fill_with_a_notch_stays_a_fill() {
    for name in [
        "a-fill-shaped-like-an-arch-stays-a-fill",
        "a-fill-open-on-one-side-stays-a-fill",
    ] {
        let screen = preview(page(name), &DEFAULT, "Below");
        assert!(filled(&screen), "{name}\n{}", screen.with_styles());
        assert_eq!(frames(&screen), 0, "{name}\n{}", screen.text());
    }
}

// Text right above the card holds its top edge in place, and the frame was
// open there: the edge gets a row of its own.
#[test]
fn an_edge_held_by_text_gets_a_row() {
    let body = page("an-edge-held-by-text-gets-a-row");
    let screen = preview(body, &DEFAULT, "Below");
    insta::assert_snapshot!(pane(&screen).join("\n"));
}

// The spaces of a line of text are the mail's too: an edge does not step
// out over them, but takes a row under them.
#[test]
fn an_edge_steps_out_past_blank_cells_only() {
    let body = page("an-edge-steps-out-past-blank-cells-only");
    let screen = preview(body, &DEFAULT, "Below");
    insta::assert_snapshot!(pane(&screen).join("\n"));
}

// The border round the whole mail prints as blanks, yet held the edge of a
// section against it on its text: the frame broke off at every line.
#[test]
fn a_frame_steps_out_onto_the_border_round_the_mail() {
    let body = page("a-frame-steps-out-onto-the-border-round-the-mail");
    let screen = preview(body, &DEFAULT, "Below");
    insta::assert_snapshot!(pane(&screen).join("\n"));
}

// A row with words beside a card's top edge is no edge of a frame: the
// blank row under it is not the card's padding to drop.
#[test]
fn a_card_beside_text_keeps_its_top_padding() {
    let body = page("a-card-beside-text-keeps-its-top-padding");
    let screen = preview(body, &DEFAULT, "Below");
    insta::assert_snapshot!(pane(&screen).join("\n"));
}

#[test]
fn a_section_with_text_only_at_its_right_gets_a_frame() {
    let body = page("a-section-with-text-only-at-its-right-gets-a-frame");
    let screen = preview(body, &DEFAULT, "Below");
    assert_eq!(frames(&screen), 1, "{}", screen.text());
}

// Words beside a box are not in it: the box still shows nothing.
#[test]
fn an_empty_box_beside_text_gets_no_frame() {
    let body = page("an-empty-box-beside-text-gets-no-frame");
    let screen = preview(body, &DEFAULT, "Below");
    assert_eq!(frames(&screen), 0, "{}", screen.text());
}

// A caption stands outside its table's border; drawn from the caption's
// top, the border ran through the caption's words.
#[test]
fn a_table_border_starts_under_its_caption() {
    let body = page("a-table-border-starts-under-its-caption");
    let screen = preview(body, &DEFAULT, "End");
    let rows = pane(&screen);
    let row = |text: &str| rows.iter().position(|r| r.contains(text)).unwrap();
    let caption = row("Domain details");
    assert!(!rows[caption].contains('│'), "{}", rows.join("\n"));
    assert!(rows[caption + 1].contains('┌'), "{}", rows.join("\n"));
    assert_eq!(row("Registrar") - caption, 2, "{}", rows.join("\n"));
}

// The last row's rule lies on the table's own bottom border in a browser;
// a details table ended in two rows of rules.
#[test]
fn a_rule_flush_against_its_box_border_is_one() {
    let body = page("a-rule-flush-against-its-box-border-is-one");
    let screen = preview(body, &DEFAULT, "End");
    let (first, _) = at(&screen, "First");
    let (last, _) = at(&screen, "Last");
    assert_eq!(last - first, 2, "{}", screen.text());
    assert!(screen.row_text(last + 1).contains('└'), "{}", screen.text());
}

/// The rows the Preview draws of the page `name`, blank ones left out and the
/// margin cut, on a terminal where a section 600 px wide leaves a margin.
fn drawn(name: &str, last: &str) -> Vec<String> {
    let run = Run {
        size: (180, 40),
        ..DEFAULT
    };

    let (mut t, _server) = started(page(name), &run);
    let rows = |screen: &Screen| -> Vec<String> {
        // Right of the list, under the header, inside the pane's own frame.
        let title: Vec<char> = screen.row_text(0).chars().collect();
        let left = title.iter().rposition(|&c| c == '┌').unwrap();
        let left = u16::try_from(left).unwrap() + 1;
        let body = screen.rect_text(left..179, 5..38);
        body.lines()
            .map(|row| row.trim().to_owned())
            .filter(|row| !row.is_empty())
            .collect()
    };

    let screen = t
        .snapshot_after(|s| rows(s).iter().any(|row| row.contains(last)))
        .unwrap();
    quit(t);
    rows(&screen)
}

/// Whether `rows` are one frame round their words: a top edge, a bottom edge
/// and both sides on each row between.
fn closed(rows: &[String]) -> bool {
    let ends =
        |row: &String, left: &[char], right: &[char]| row.starts_with(left) && row.ends_with(right);

    let [top, inside @ .., bottom] = rows else {
        return false;
    };

    ends(top, &['┌', '╭'], &['┐', '╮'])
        && ends(bottom, &['└', '╰'], &['┘', '╯'])
        && inside.iter().all(|r| ends(r, &['│', '├'], &['│', '┤']))
}

// The band under this card closes it in a browser: eight pixels of fill were
// no rule here, and the box ended in two loose sides.
#[test]
fn a_box_with_one_side_missing_is_closed() {
    let rows = drawn("a-box-with-one-side-missing-is-closed", "submitted");
    assert_eq!(rows.len(), 3, "{rows:#?}");
    assert!(closed(&rows), "{rows:#?}");
    // Its corners are round at the top only, and the band is another box.
    assert!(rows[2].starts_with('╰'), "{rows:#?}");
}

// A cell in the colour of its section split the section in two frames, with
// a grey bar for the cell between them.
#[test]
fn a_fill_in_the_colour_under_it_is_no_control() {
    let rows = drawn("a-fill-in-the-colour-under-it-is-no-control", "questions");
    assert!(closed(&rows), "{rows:#?}");
    assert!(rows.iter().any(|row| row.contains("Phone")), "{rows:#?}");
}

// A link alone in a table of the section's colour was let out as a button,
// and its section, no rectangle any more, stayed a slab.
#[test]
fn a_link_in_its_sections_colour_is_no_button() {
    let rows = drawn("a-link-in-its-sections-colour-is-no-button", "survey");
    assert!(closed(&rows), "{rows:#?}");
}

// With words on the mail's last row the edge had no row to move to.
#[test]
fn a_frame_at_the_mails_end_gets_its_edge() {
    let rows = drawn("a-frame-at-the-mails-end-gets-its-edge", "Available");
    assert_eq!(rows.len(), 5, "{rows:#?}");
    assert!(closed(&rows), "{rows:#?}");
}

// The rule parted this block from a second one, which the mail does not
// have: it read as an empty row of a table.
#[test]
fn a_rule_with_nothing_under_it_goes() {
    let rows = drawn("a-rule-with-nothing-under-it-goes", "subscribed");
    let card = &rows[1..rows.len() - 1];
    assert_eq!(card.len(), 4, "{rows:#?}");
    assert!(closed(card), "{rows:#?}");
}

// The logo over the rule went, and the rule was the first thing in the card.
#[test]
fn a_rule_with_nothing_over_it_goes() {
    let rows = drawn("a-rule-with-nothing-over-it-goes", "machine");
    let card = &rows[..rows.len() - 1];
    assert_eq!(card.len(), 3, "{rows:#?}");
    assert!(closed(card), "{rows:#?}");
}

// A title's line is narrower than the frame, and the words it parts the
// title from need not stand right under it.
#[test]
fn a_short_rule_over_a_button_stays() {
    let rows = drawn("a-short-rule-over-a-button-stays", "Bye");
    assert!(rows.iter().any(|row| row.contains("───  ")), "{rows:#?}");
}

// A header and a body box four pixels apart are one card, and its corners
// are of one style.
#[test]
fn frames_that_meet_share_an_edge() {
    let rows = drawn("frames-that-meet-share-an-edge", "Bye");
    let card = &rows[1..rows.len() - 1];
    assert_eq!(card.len(), 5, "{rows:#?}");
    assert!(closed(card), "{rows:#?}");
    assert!(
        card[0].starts_with('╭') && card[4].ends_with('╯'),
        "{rows:#?}"
    );
    assert!(
        card[2].starts_with('├') && card[2].ends_with('┤'),
        "{rows:#?}"
    );
}

#[test]
fn a_rule_across_a_frame_joins_its_sides() {
    let rows = drawn("a-rule-across-a-frame-joins-its-sides", "Bye");
    let card = &rows[1..rows.len() - 1];
    assert!(closed(card), "{rows:#?}");
    let joined = |row: &&String| row.starts_with('├') && row.ends_with('┤');
    assert_eq!(card.iter().filter(joined).count(), 1, "{rows:#?}");
}

// The frame stood right beside the mail's own bar, as a second line.
#[test]
fn a_section_with_a_bar_down_its_side_gets_no_frame() {
    let rows = drawn(
        "a-section-with-a-bar-down-its-side-gets-no-frame",
        "See you",
    );
    let quote = &rows[1..rows.len() - 1];
    assert!(quote.iter().any(|row| row.contains("packed")), "{rows:#?}");
    for row in quote {
        assert_eq!(row.matches('│').count(), 1, "{rows:#?}");
        assert!(!row.contains(['┌', '└', '─']), "{rows:#?}");
    }
}

// A rule over a card is the edge of what stands above it, not a bar down
// the card's side: the card keeps its frame.
#[test]
fn a_card_under_a_rule_keeps_its_frame() {
    let rows = drawn("a-card-under-a-rule-keeps-its-frame", "Bye");
    let card = &rows[1..rows.len() - 1];
    assert_eq!(card.len(), 3, "{rows:#?}");
    assert!(closed(card), "{rows:#?}");
}

// Words right beside a card run on past its edge: a row put in there would
// cut them in two, and a frame open at the top is worse than none.
#[test]
fn a_card_with_no_room_for_an_edge_gets_no_frame() {
    let rows = drawn("a-card-with-no-room-for-an-edge-gets-no-frame", "Bye");
    let text = rows.join("\n");
    assert!(text.contains("Card one"), "{text}");
    assert!(!text.contains(['┌', '│', '└']), "{text}");
}

// An empty cell draws only the edges its neighbours do not: given its own
// ones beside them, it stood in the table as a box apart.
#[test]
fn an_empty_cell_keeps_its_tables_rules() {
    let rows = drawn("an-empty-cell-keeps-its-tables-rules", "Bye");
    let table = &rows[..rows.len() - 1];
    assert!(closed(table), "{rows:#?}");
    let corners = |row: &String| row.contains(['┌', '┐', '└', '┘']);
    let ruled = |row: &&String| row.matches('├').count() == 3;
    assert_eq!(table.iter().filter(ruled).count(), 2, "{rows:#?}");
    assert!(!table[1..table.len() - 1].iter().any(corners), "{rows:#?}");
}

// The row put in for the frame's top edge parts the bar from the box over it.
#[test]
fn a_bar_that_starts_under_a_box_is_not_drawn_up_to_it() {
    let body = page("a-bar-that-starts-under-a-box-is-not-drawn-up-to-it");
    let screen = preview(body, &DEFAULT, "Below");
    let rows = pane(&screen);
    let first = rows.iter().position(|row| row.contains("Beside")).unwrap();
    assert_eq!(rows[first].matches('│').count(), 3, "{rows:#?}");
    let edge = rows[first - 1].trim();
    assert!(edge.starts_with('┌') && edge.ends_with('┐'), "{rows:#?}");
}

// Without the fill, the rows put in for the inner frame would cut the outer
// section in three, too low for a frame each.
#[test]
fn a_row_put_into_a_section_goes_on_in_its_fill() {
    let body = page("a-row-put-into-a-section-goes-on-in-its-fill");
    let screen = preview(body, &DEFAULT, "Below");
    assert_eq!(frames(&screen), 2, "{}", screen.text());
}

#[test]
fn a_side_moved_out_leaves_the_fill_under_it() {
    let body = page("a-side-moved-out-leaves-the-fill-under-it");
    let screen = preview(body, &DEFAULT, "Below");
    let (row, col) = at(&screen, "│ One");
    assert_eq!(bg(&screen, row, col), Color::Default, "{}", screen.text());
    assert!(matches!(bg(&screen, row, col + 1), Color::Rgb(..)));
}

// Rounded with the corner under it, it would be the end of a frame.
#[test]
fn a_corner_with_no_edge_stays_square() {
    let body = page("a-corner-with-no-edge-stays-square");
    let screen = preview(body, &DEFAULT, "Below");
    let rows = pane(&screen).join("\n");
    assert!(rows.contains('┌') && rows.contains('╰'), "{rows}");
}

// The edges of the two boxes meet in the last row, past which there is no
// blank one to drop.
#[test]
fn a_box_cut_off_at_the_end_of_the_mail_still_shows() {
    let body = page("a-box-cut-off-at-the-end-of-the-mail-still-shows");
    let screen = preview(body, &DEFAULT, "One");
    let rows = pane(&screen);
    let one = rows.iter().position(|row| row.contains("One")).unwrap();
    assert!(rows[one - 1].trim().starts_with('┌'), "{rows:#?}");
}

// Words in the row of a rule keep it, and the bar it ends in hides none.
#[test]
fn a_rule_that_ends_in_a_bar_stays_beside_words() {
    let body = page("a-rule-that-ends-in-a-bar-stays-beside-words");
    let screen = preview(body, &DEFAULT, "Below");
    let rows = pane(&screen);
    assert!(rows.iter().any(|row| row.contains("─┤Beside")), "{rows:#?}");
}
