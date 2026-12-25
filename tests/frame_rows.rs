//! The rows of the rendered View where frames, rules and fills meet, each run
//! that has a role as `[role|run]`.

use crate::support;

use support::layout::rows;

/// The rows of `tests/fixtures/html/{name}.html`, in a pane 74 columns wide.
fn drawn(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/html/{name}.html",
        env!("CARGO_MANIFEST_DIR")
    );
    let html = std::fs::read_to_string(path).unwrap();
    rows(&html, "roles", "74").join("\n")
}

// The edge two boxes share sets them apart without the blank rows each pads
// itself with, and boxes a column apart are of one width.
#[test]
fn two_boxes_that_meet_lose_the_padding_at_their_edge() {
    insta::assert_snapshot!(drawn("two-boxes-that-meet-lose-the-padding-at-their-edge"));
}

// A rule that ends right at the boxes is no part of their edge: the two
// still share it, and what stands beside them moves up with it.
#[test]
fn a_rule_flush_against_two_boxes_stays_a_rule() {
    insta::assert_snapshot!(drawn("a-rule-flush-against-two-boxes-stays-a-rule"));
}

// Three frames side by side in one row are three: only the outer one is
// rounded.
#[test]
fn boxes_flush_in_a_rounded_box_keep_their_own_corners() {
    insta::assert_snapshot!(drawn("boxes-flush-in-a-rounded-box-keep-their-own-corners"));
}

// The side the inner line cuts ends in no corner, so the frame round it is
// none to round alike.
#[test]
fn a_frame_cut_by_a_line_keeps_its_corners() {
    insta::assert_snapshot!(drawn("a-frame-cut-by-a-line-keeps-its-corners"));
}

// The sides of the card need two columns: the ones taken are blank in every
// row, and the box under it keeps its right side.
#[test]
fn a_card_as_wide_as_the_pane_takes_its_columns_from_blank_ones() {
    insta::assert_snapshot!(drawn(
        "a-card-as-wide-as-the-pane-takes-its-columns-from-blank-ones"
    ));
}

// The first column of the fill is no blank one.
#[test]
fn a_column_for_a_side_is_not_taken_from_a_fill() {
    insta::assert_snapshot!(drawn("a-column-for-a-side-is-not-taken-from-a-fill"));
}

// One blank column next to the word at the right goes, not one of the gap.
#[test]
fn a_column_for_a_side_leaves_the_words_at_the_edge() {
    insta::assert_snapshot!(drawn("a-column-for-a-side-leaves-the-words-at-the-edge"));
}

// The page is measured with the columns the sides were given.
#[test]
fn a_band_over_most_of_a_mail_keeps_both_sides() {
    insta::assert_snapshot!(drawn("a-band-over-most-of-a-mail-keeps-both-sides"));
}

// Text holds the left side, with no column to spare; the side still runs to
// the bottom, whose corners are round as those at the top.
#[test]
fn text_over_the_side_of_a_card_leaves_it_one_card() {
    insta::assert_snapshot!(drawn("text-over-the-side-of-a-card-leaves-it-one-card"));
}

// A chart's bars are something to look at, however pale their colour.
#[test]
fn a_rule_over_bars_of_colour_stays() {
    insta::assert_snapshot!(drawn("a-rule-over-bars-of-colour-stays"));
}

#[test]
fn a_rule_over_bars_of_a_strong_colour_stays() {
    insta::assert_snapshot!(drawn("a-rule-over-bars-of-a-strong-colour-stays"));
}

// The later of two rules goes, and the first one parts the words of both.
#[test]
fn a_rule_over_a_shorter_rule_stays() {
    insta::assert_snapshot!(drawn("a-rule-over-a-shorter-rule-stays"));
}

// The second rule starts further right and ends past the first.
#[test]
fn a_rule_over_a_longer_rule_goes() {
    insta::assert_snapshot!(drawn("a-rule-over-a-longer-rule-goes"));
}

// The digit stands over the bar, not over the rule beside it.
#[test]
fn a_rule_beside_a_bar_is_not_kept_by_words_over_the_bar() {
    insta::assert_snapshot!(drawn(
        "a-rule-beside-a-bar-is-not-kept-by-words-over-the-bar"
    ));
}

// The two boxes would share an edge, but the row to fold holds the third
// one's side over its bottom edge.
#[test]
fn a_box_that_ends_beside_two_boxes_keeps_its_bottom() {
    insta::assert_snapshot!(drawn("a-box-that-ends-beside-two-boxes-keeps-its-bottom"));
}

// The third box runs through the row that goes, and only gets shorter.
#[test]
fn a_tall_box_beside_two_boxes_stays_whole() {
    insta::assert_snapshot!(drawn("a-tall-box-beside-two-boxes-stays-whole"));
}

// To share an edge the upper box would take the column of the fill.
#[test]
fn a_box_does_not_widen_over_what_stands_beside_it() {
    insta::assert_snapshot!(drawn("a-box-does-not-widen-over-what-stands-beside-it"));
}

#[test]
fn a_box_over_two_columns_joins_the_line_between_them() {
    insta::assert_snapshot!(drawn("a-box-over-two-columns-joins-the-line-between-them"));
}

#[test]
fn a_rounded_box_in_the_corner_of_another_joins_it() {
    insta::assert_snapshot!(drawn("a-rounded-box-in-the-corner-of-another-joins-it"));
}

#[test]
fn a_line_through_the_side_of_a_box_crosses_it() {
    insta::assert_snapshot!(drawn("a-line-through-the-side-of-a-box-crosses-it"));
}

// The row put in for the frame lies between a filled row and a bare one: the
// bar goes on through it, the fill does not.
#[test]
fn a_bar_that_runs_off_a_fill_loses_the_fill() {
    insta::assert_snapshot!(drawn("a-bar-that-runs-off-a-fill-loses-the-fill"));
}

// The bar ends at the bottom edge of its box, so the row put in over that
// edge holds only the sides of the box.
#[test]
fn a_bar_that_ends_at_an_edge_ends_over_a_new_row() {
    insta::assert_snapshot!(drawn("a-bar-that-ends-at-an-edge-ends-over-a-new-row"));
}

// Higher than a screen, but under three fifths of the mail.
#[test]
fn a_tall_card_in_a_longer_mail_is_framed() {
    insta::assert_snapshot!(drawn("a-tall-card-in-a-longer-mail-is-framed"));
}

// Half of its edge is drawn, which is not most of it.
#[test]
fn a_badge_with_a_line_over_and_under_it_is_framed() {
    insta::assert_snapshot!(drawn("a-badge-with-a-line-over-and-under-it-is-framed"));
}

// The two rules are most of its edge, the last row of the mail included.
#[test]
fn a_card_between_two_rules_at_the_end_gets_no_frame() {
    insta::assert_snapshot!(drawn("a-card-between-two-rules-at-the-end-gets-no-frame"));
}

// The band is a page's height only with its last row counted.
#[test]
fn a_card_in_a_filled_band_is_framed() {
    insta::assert_snapshot!(drawn("a-card-in-a-filled-band-is-framed"));
}

// The cells at the left are the outer section's.
#[test]
fn a_frame_does_not_step_onto_the_fill_round_it() {
    insta::assert_snapshot!(drawn("a-frame-does-not-step-onto-the-fill-round-it"));
}
