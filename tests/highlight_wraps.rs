//! A Highlight copies the lines as the mail has them, without the breaks
//! Postal wrapped them at.

use crate::support;

use std::fs;

use support::{
    fake_body::FakeBody,
    fake_imap::FakeImap,
    highlight::{
        LONG, at, clicks, clipboard, copied, copy_from, drag, find, hello, highlighted, open,
        open_local, rest,
    },
    home::Home,
    quit,
    rendered::page,
};
use termlens::{Key, MouseButton};

const PARAGRAPH: &str = "One paragraph goes on well past the edge of the pane it is shown in, \
                         and it is one line in the mail, however many rows it takes here.";

// Of the breaks only the mail's own are left, with what each took: a space,
// two of them, or nothing inside a word; a quote's prefix stands once.
#[test]
fn a_copy_of_plain_text_has_no_breaks_of_postals_own() {
    let wide = "The words of this one stop just where the pane does, two spaces after it";
    let mail = format!(
        "{PARAGRAPH}\n> {PARAGRAPH}\n> > short\n{LONG}\n\n    let x = 1;\n{wide}  there\nThe end"
    );
    let (mut t, _server, _home, _browser) =
        open(FakeBody::plain(&mail.replace('\n', "\r\n")), "The end");
    copy_from(&mut t, "One paragraph");
    copied(&mut t, &mail);
    // The prefix a row repeats is not highlighted: it is not copied.
    let shown = highlighted(&t.screen());
    assert_eq!(shown.matches('>').count(), 3, "{shown}");
    quit(t);
}

const HTML_COPY: &str = "\
First paragraph with a link that opens and words enough to go on past the edge of the pane it is in.

A line the mail breaks here,
and one more of its lines, long enough that the pane has to break it again somewhere.

• An item of a list that is long enough to wrap, and hang under its own first word.
• Short

let first = 1;
    let second = 2;

Last";

// A row that wrapped goes on after its indent, and a block, a break of the
// mail's and a line of code start anew.
#[test]
fn a_copy_of_html_has_no_breaks_of_postals_own() {
    let (mut t, _server, _home, _browser) = open(page("highlight_wraps"), "Last");
    copy_from(&mut t, "First paragraph");
    copied(&mut t, HTML_COPY);
    t.send(Key::Char('v')).unwrap();
    t.wait_until(|s| highlighted(s).is_empty() && find(s, "Last").is_some())
        .unwrap();
    copy_from(&mut t, "First paragraph");
    copied(&mut t, HTML_COPY);
    quit(t);
}

// A quote's prefix is Postal's, and stands once.
#[test]
fn a_quote_in_the_text_view_copies_its_prefix_once() {
    let (mut t, _server, _home, _browser) = open(page("highlight_quote"), "Last");
    t.send(Key::Char('v')).unwrap();
    t.wait_until(|s| find(s, "> One").is_some()).unwrap();
    copy_from(&mut t, "> One");
    copied(&mut t, &format!("> {PARAGRAPH}\n\nLast"));
    quit(t);
}

// A drag that ends on it takes neither it nor the blank the row wrapped at.
#[test]
fn a_drag_ending_on_a_repeated_prefix_stops_at_the_row_before() {
    let quote = FakeBody::plain(&format!("> {PARAGRAPH}\r\nLast"));
    let (mut t, _server, _home, _browser) = open(quote, "Last");
    let screen = t.screen();
    let (col, row) = at(&screen, "> One");
    let first: String = screen
        .row_text(row)
        .chars()
        .skip(usize::from(col))
        .collect();
    t.drag(MouseButton::Left, col, row, col + 1, row + 1)
        .unwrap();
    copied(&mut t, first.trim_end_matches([' ', '│']));
    quit(t);
}

// Columns copy row by row as shown, though each wraps, and so do a float and
// the text beside it.
#[test]
fn a_copy_of_columns_goes_row_by_row() {
    let (mut t, _server, _home, _browser) = open(page("highlight_columns"), "Last");
    for (from, to) in [("Left", "wraps too"), ("Aside", "that wrap")] {
        let screen = t.screen();
        drag(&mut t, from, to);
        t.wait_until(|s| clipboard(s).starts_with(from) && clipboard(s).contains(to))
            .unwrap();
        let shown = at(&screen, to).1 - at(&screen, from).1 + 1;
        assert!(shown > 1, "{screen}");
        let after = t.screen();
        assert_eq!(clipboard(&after).lines().count(), usize::from(shown));
    }

    quit(t);
}

// A box in a line and a picture's name are words of it. Two boxes that touch
// are two words: they are not glued.
#[test]
fn a_box_in_a_line_is_a_word_of_it() {
    let (mut t, _server, _home, _browser) = open(page("highlight_boxes"), "Last");
    let boxed = at(&t.screen(), "Press");
    clicks(&mut t, 3, boxed);
    copied(
        &mut t,
        "Press Accept to say that you will be there, or let the sender know with a word of your own.",
    );
    rest();
    let named = at(&t.screen(), "shows where");
    clicks(&mut t, 3, named);
    t.wait_until(|s| {
        let text = clipboard(s);
        text.starts_with("Our ") && text.ends_with("the day you come.") && text.lines().count() == 1
    })
    .unwrap();
    rest();
    let second = at(&t.screen(), "Contact");
    assert!(second.1 > at(&t.screen(), "Products").1, "{}", t.screen());
    clicks(&mut t, 2, second);
    copied(&mut t, "Contact");
    quit(t);
}

const EVENT: &str = "BEGIN:VCALENDAR\r\nMETHOD:REQUEST\r\nBEGIN:VEVENT\r\nUID:wrap@example.com\r\n\
     DTSTART:20261203T140000Z\r\nSUMMARY:Planning\r\n\
     LOCATION:The large room on the second floor behind the kitchen\\, where the old printer stood\r\n\
     END:VEVENT\r\nEND:VCALENDAR\r\n";

#[test]
fn a_field_of_an_invitation_copies_as_one_line() {
    let body = FakeBody::multipart(
        "alternative",
        vec![
            FakeBody::plain("Last"),
            FakeBody::text("calendar", "7bit", EVENT),
        ],
    );
    let (mut t, _server, _home, _browser) = open(body, "Last");
    drag(&mut t, "The large", "stood");
    copied(
        &mut t,
        "The large room on the second floor behind the kitchen, where the old printer stood",
    );
    quit(t);
}

// The label's columns and a prefix the value repeats both go.
#[test]
fn a_quoted_field_of_an_invitation_copies_its_prefix_once() {
    let event = EVENT.replace("LOCATION:", "LOCATION:> ");
    let body = FakeBody::multipart(
        "alternative",
        vec![
            FakeBody::plain("Last"),
            FakeBody::text("calendar", "7bit", event),
        ],
    );
    let (mut t, _server, _home, _browser) = open(body, "Last");
    drag(&mut t, "> The large", "stood");
    copied(
        &mut t,
        "> The large room on the second floor behind the kitchen, where the old printer stood",
    );
    quit(t);
}

#[test]
fn a_long_link_of_an_invitation_copies_whole() {
    let link = LONG.replace("example.com", "meet.google.com");
    let event = EVENT.replace("SUMMARY:", &format!("DESCRIPTION:{link}\r\nSUMMARY:"));
    let body = FakeBody::multipart(
        "alternative",
        vec![
            FakeBody::plain("Last"),
            FakeBody::text("calendar", "7bit", event),
        ],
    );
    let (mut t, _server, _home, _browser) = open(body, "Last");
    let (col, row) = at(&t.screen(), "https://");
    t.drag(MouseButton::Left, col, row, 118, row + 1).unwrap();
    copied(&mut t, &link);
    quit(t);
}

#[test]
fn a_link_of_an_invitation_starts_a_line_of_its_own() {
    let event = EVENT.replace(
        "SUMMARY:",
        "DESCRIPTION:https://meet.google.com/abc-defg-hij\r\nSUMMARY:",
    );
    let body = FakeBody::multipart(
        "alternative",
        vec![
            FakeBody::plain("Last"),
            FakeBody::text("calendar", "7bit", event),
        ],
    );
    let (mut t, _server, _home, _browser) = open(body, "Last");
    drag(&mut t, "stood", "hij");
    copied(
        &mut t,
        "stood\nJoin       https://meet.google.com/abc-defg-hij",
    );
    quit(t);
}

// The edges of a box are rows of the pane, not of the mail.
#[test]
fn a_copy_over_a_box_has_no_rows_for_its_edges() {
    let (mut t, _server, _home, _browser) = open(page("highlight_bordered"), "Last");
    copy_from(&mut t, "Above");
    copied(&mut t, "Above\n\nBoxed\n\nLast");
    quit(t);
}

// The last row of the cell is like the start of the paragraph right under it:
// taken for it, the paragraph itself was found nowhere.
#[test]
fn a_paragraph_that_starts_like_a_wrapped_cell_copies_as_one_line() {
    let (mut t, _server, _home, _browser) = open(page("highlight_like_a_cell"), "Item");
    t.send(Key::Char('v')).unwrap();
    t.wait_until(|s| find(s, "in the mail").is_some()).unwrap();
    drag(&mut t, "Item two", "in the mail");
    copied(
        &mut t,
        "Item two is a paragraph with words enough to wrap at the edge, one line in the mail",
    );
    quit(t);
}

/// The columns of text in the pane of `open`.
const PANE: usize = 74;

// The row is full to its last column, so the break takes both spaces.
#[test]
fn both_spaces_a_full_row_breaks_at_are_copied() {
    let line = format!("{} full  there", "a".repeat(PANE - 5));
    let (mut t, _server, _home, _browser) = open(FakeBody::plain(&line), "there");
    copy_from(&mut t, "aaa");
    copied(&mut t, &line);
    quit(t);
}

// The blank a line ends in takes no row of its own, quoted or not.
#[test]
fn a_blank_past_the_edge_makes_no_line() {
    let full = "a".repeat(PANE - 5) + " full";
    let quoted = "b".repeat(PANE - 7) + " full";
    let mail = format!("Start\n{full} \n> {quoted}  \nThe end");
    let (mut t, _server, _home, _browser) =
        open(FakeBody::plain(&mail.replace('\n', "\r\n")), "The end");
    copy_from(&mut t, "Start");
    copied(&mut t, &format!("Start\n{full}\n> {quoted}\nThe end"));
    quit(t);
}

#[test]
fn a_paragraph_as_wide_as_the_pane_is_copied_to_its_edge() {
    let full = "a".repeat(PANE - 5) + " full";
    let (mut t, _server, _home, _browser) = open(FakeBody::plain(&full), "full");
    let place = at(&t.screen(), "full");
    clicks(&mut t, 3, place);
    copied(&mut t, &full);
    quit(t);
}

// Only the prefix a row repeats goes, not a `>` of the text after it.
#[test]
fn a_mark_like_a_quotes_in_the_text_is_copied() {
    let mail = format!("{}aaaa > > > bbbb\nThe end", "> ".repeat(PANE / 2 - 2));
    let (mut t, _server, _home, _browser) =
        open(FakeBody::plain(&mail.replace('\n', "\r\n")), "The end");
    copy_from(&mut t, "> >");
    copied(&mut t, &mail);
    quit(t);
}

// A cell that wrapped is no line of the mail's, though a later one starts so.
#[test]
fn a_wrapped_cell_leaves_the_text_after_it_joined() {
    let (mut t, _server, _home, _browser) = open(page("highlight_cells"), "Last");
    t.send(Key::Char('v')).unwrap();
    t.wait_until(|s| find(s, "> > Between").is_some()).unwrap();
    drag(&mut t, "Between", "in the mail");
    copied(
        &mut t,
        "Between them stands a paragraph with words enough to wrap at the edge, one line in the mail",
    );
    quit(t);
}

// Copied within the time a wait allows, however long a line. A Draft wraps
// as a plain Message does: a tab is four spaces, a quote repeats its prefix.
#[test]
fn a_long_line_of_a_draft_copies_as_one() {
    let long = "word ".repeat(4000);
    let server = FakeImap::start(hello());
    let home = Home::for_server(&server);
    let written = home.xdg_config_home().join("long");
    let text = format!("To: bob@example.com\nSubject: Long\n\n> Start\t{long}end\n");
    fs::write(&written, text).unwrap();
    let mut t = home
        .terminal()
        .size(100, 30)
        .env("EDITOR", format!("cp '{}'", written.display()))
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Hello")).unwrap();
    t.send(Key::Char('c')).unwrap();
    t.wait_until(|s| s.contains("Saved to Drafts")).unwrap();
    open_local(&mut t);
    t.wait_until(|s| s.contains(" Draft ") && s.contains("Start"))
        .unwrap();
    assert!(find(&t.screen(), "> word").is_some(), "{}", t.screen());
    let start = at(&t.screen(), "Start");
    clicks(&mut t, 3, start);
    copied(&mut t, &format!("> Start    {long}end"));
    quit(t);
}
