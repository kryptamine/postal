use ratatui::{buffer::Buffer, layout::Rect, style::Style};
use unicode_width::UnicodeWidthStr;

use crate::{
    domain::attachment::Attachment, domain::message::Message, render::header_date,
    render::icons::STAR, ui::frame::theme::Theme, ui::preview::attachment_line,
    ui::preview::hint_keys::HintKeys, ui::widgets::truncate,
};

/// The labels, padded so the values line up; the Subject last, which a
/// stack leaves out for its border's.
const LABELS: [&str; 3] = ["From    ", "To      ", "Subject "];
const STACKED: usize = LABELS.len() - 1;
/// The row of the attachments, in the Preview and in a stack.
pub const ATTACHMENTS: usize = LABELS.len();
pub const STACKED_ATTACHMENTS: usize = STACKED;
pub const LABEL_WIDTH: u16 = 8;
/// Columns between the `From` value and the date at the row's right.
const DATE_GAP: u16 = 2;
/// Left of the date on a Message that joined the open Thread.
const NEW: &str = "new";
const NEW_WIDTH: u16 = 3;
/// The Star left of the date, and the blank after it.
pub const STAR_WIDTH: u16 = 2;

/// The header rows over a body in the Preview, with the rule under them;
/// a Message with attachments lists them in one more.
pub fn rows(message: Option<&Message>) -> usize {
    LABELS.len() + attachment_rows(message) + 1
}

/// A stack's header rows, ending in a blank one.
pub fn stack_rows(message: &Message) -> usize {
    STACKED + attachment_rows(Some(message)) + 1
}

fn attachment_rows(message: Option<&Message>) -> usize {
    usize::from(message.is_some_and(|m| !m.attachments.is_empty()))
}

/// Where a header row `row` has its value, right of the label.
fn value_area(row: Rect) -> Rect {
    Rect {
        x: row.x + LABEL_WIDTH.min(row.width),
        width: row.width.saturating_sub(LABEL_WIDTH),
        ..row
    }
}

/// The attachment of `message` its row of them, drawn in `row`, names at
/// column `x` of the screen, with its place among them.
pub fn attachment_at(message: &Message, row: Rect, x: u16) -> Option<(usize, Attachment<'_>)> {
    let area = value_area(row);
    let column = usize::from(x.checked_sub(area.x)?);
    attachment_line::at(&message.attachments, usize::from(area.width), column)
}

/// Each header row of `message`: its label, its value and the value's style.
pub fn fields<'a>(theme: &Theme, message: &'a Message) -> [(&'static str, &'a str, Style); 3] {
    let [from, to, subject] = LABELS;
    [
        (from, &message.from, theme.sender_of(message)),
        (to, &message.to, theme.sender),
        (subject, &message.subject, theme.subject),
    ]
}

/// Draws header row `field` of `message` in `row`, the date at the right
/// of the first. A row too narrow for both leaves the date out. `labels`
/// go on the attachment line in hint mode.
pub fn draw(
    theme: &Theme,
    buf: &mut Buffer,
    row: Rect,
    (message, field): (&Message, usize),
    labels: Option<&HintKeys>,
) {
    let Some(&(label, value, style)) = fields(theme, message).get(field) else {
        return attachments(theme, buf, row, message, labels);
    };

    let row = if field == 0 {
        dated(theme, buf, row, message, false)
    } else {
        row
    };

    labelled(theme, buf, row, label, (value, style));
}

/// Where a header's first row has what stands in it.
struct FirstRow {
    field: Rect,
    /// The column of the date; `None` in a row too narrow for it.
    date: Option<u16>,
    /// The column of the Star, before the date or in its place.
    star: Option<u16>,
    /// The column of `new`, on a Message that joined the open Thread.
    new: Option<u16>,
}

impl FirstRow {
    fn of(row: Rect, message: &Message, date: &str, fresh: bool) -> Self {
        let date_width = u16::try_from(date.width()).unwrap_or(u16::MAX);
        let fits = |width: u16| row.width >= LABEL_WIDTH.saturating_add(width);
        let dated = fits(date_width.saturating_mul(2).saturating_add(DATE_GAP));
        let starred = message.starred && fits(DATE_GAP);
        let marked = dated && fits(2 * (DATE_GAP + date_width) + NEW_WIDTH);
        let mut end = row.right();
        let mut take = |wanted: bool, width: u16| {
            wanted.then(|| {
                end -= width;
                end
            })
        };

        let date = take(dated, date_width);
        let star = take(starred, if dated { STAR_WIDTH } else { 1 });
        let new = take(fresh && marked, NEW_WIDTH + DATE_GAP);
        let gap = if end < row.right() { DATE_GAP } else { 0 };
        Self {
            field: Rect {
                width: end - row.x - gap,
                ..row
            },
            date,
            star,
            new,
        }
    }
}

/// Draws the date at the right of `row`, the Star and, when `fresh`, `new`
/// before it; the rest of `row`.
fn dated(theme: &Theme, buf: &mut Buffer, row: Rect, message: &Message, fresh: bool) -> Rect {
    let date = header_date::date(&message.received);
    let first = FirstRow::of(row, message, date.as_str(), fresh);
    if let Some(x) = first.date {
        buf.set_string(x, row.y, date.as_str(), theme.muted);
    }

    if let Some(x) = first.star {
        buf.set_string(x, row.y, STAR, theme.marker);
    }

    if let Some(x) = first.new {
        buf.set_string(x, row.y, NEW, theme.marker);
    }

    first.field
}

/// Where row `field` of `message`'s header, drawn in `row`, has its value,
/// between its label and the date.
pub fn value(row: Rect, (message, field): (&Message, usize), fresh: bool) -> Rect {
    if field > 0 {
        return value_area(row);
    }

    let date = header_date::date(&message.received);
    value_area(FirstRow::of(row, message, date.as_str(), fresh).field)
}

fn labelled(
    theme: &Theme,
    buf: &mut Buffer,
    row: Rect,
    label: &str,
    (value, style): (&str, Style),
) {
    buf.set_stringn(row.x, row.y, label, usize::from(row.width), theme.field);
    truncate::draw(buf, value_area(row), value, style);
}

/// The icon in the label column, and the attachments where values go.
fn attachments(
    theme: &Theme,
    buf: &mut Buffer,
    row: Rect,
    message: &Message,
    labels: Option<&HintKeys>,
) {
    if message.attachments.is_empty() || row.is_empty() {
        return;
    }

    buf.set_stringn(row.x, row.y, theme.icons.attachment(), 1, theme.field);
    attachment_line::draw(theme, buf, value_area(row), &message.attachments, labels);
}

/// Draws row `field` of `message`'s header in a stack, which has no Subject;
/// `fresh` marks a Message that joined the open Thread.
pub fn draw_stacked(
    theme: &Theme,
    buf: &mut Buffer,
    row: Rect,
    (message, field): (&Message, usize),
    (labels, fresh): (Option<&HintKeys>, bool),
) {
    if field == 0 {
        let [(label, value, style), ..] = fields(theme, message);
        let row = dated(theme, buf, row, message, fresh);
        labelled(theme, buf, row, label, (value, style));
    } else if field < STACKED {
        draw(theme, buf, row, (message, field), None);
    } else if field == STACKED_ATTACHMENTS {
        attachments(theme, buf, row, message, labels);
    }
}
