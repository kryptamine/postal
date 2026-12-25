//! Where the centred lines of HTML mail break in the rendered View.

use crate::support;

use support::rendered::{DEFAULT, html, page, pane, preview};

// The second of two centred lines was whatever did not fit, one short word.
#[test]
fn a_centred_block_of_two_lines_breaks_evenly() {
    let body = page("a-centred-block-of-two-lines-breaks-evenly");
    let screen = preview(body, &DEFAULT, "You are receiving");
    let rows = pane(&screen);
    let first = rows
        .iter()
        .position(|r| r.contains("You are receiving"))
        .unwrap();
    assert_eq!(
        rows[first].trim(),
        "You are receiving this email because",
        "{}",
        rows.join("\n")
    );
    assert_eq!(rows[first + 1].trim(), "you are subscribed to this thread.");
}

#[test]
fn a_break_in_a_centred_block_stays() {
    let body = page("a-break-in-a-centred-block-stays");
    let screen = preview(body, &DEFAULT, "You are receiving");
    let rows = pane(&screen);
    let first = rows.iter().position(|r| r.contains("Ann Lee")).unwrap();
    let block: Vec<&str> = rows[first..first + 3].iter().map(|r| r.trim()).collect();
    assert_eq!(
        block,
        [
            "Ann Lee, 1 Main Street, Springfield",
            "You are receiving this email because",
            "you are subscribed to this thread.",
        ]
    );
}

// The first line of the second block is indented, which leaves its words no
// room to break evenly.
#[test]
fn a_block_with_no_room_to_even_out_stays_alone() {
    let body = page("a-block-with-no-room-to-even-out-stays-alone");
    let screen = preview(body, &DEFAULT, "this thread.");
    let rows = pane(&screen);
    let words: Vec<&str> = rows
        .iter()
        .map(|r| r.trim())
        .filter(|r| r.contains(char::is_alphabetic))
        .collect();
    assert_eq!(
        words,
        [
            "You are receiving this email because",
            "you are subscribed to this thread.",
            "You are receiving this email because you are subscribed to",
            "this thread.",
        ]
    );
}

#[test]
fn even_lines_in_a_cell_leave_the_next_column_as_it_was() {
    let body = html(
        "<table width=\"520\"><tr>\
         <td width=\"50%\" style=\"text-align:center\">\
         You are receiving this email because you asked</td>\
         <td width=\"50%\">Short, effective core sessions you can layer \
         onto your main workouts.</td></tr></table>",
    );
    let screen = preview(body, &DEFAULT, "You are receiving");
    let rows = pane(&screen).join("\n");
    for line in [
        "You are receiving this      Short, effective core sessions",
        "email because you asked     you can layer onto your main",
    ] {
        assert!(rows.contains(line), "{rows}");
    }
}
