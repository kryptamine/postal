use ratatui::{buffer::Buffer, layout::Rect, style::Style};
use unicode_width::UnicodeWidthStr;

use crate::{
    domain::attachment::Attachment,
    domain::message::Message,
    render::header_date,
    render::icons::STAR,
    ui::frame::label_chips::{Fitted, Names},
    ui::frame::theme::Theme,
    ui::preview::attachment_line,
    ui::preview::hint_keys::HintKeys,
    ui::widgets::truncate,
};

pub const LABEL_WIDTH: u16 = 8;
/// From, To and Subject, which the Preview always has.
const FIELDS: usize = 3;
/// Columns between the `From` value and the date at the row's right.
const DATE_GAP: u16 = 2;
/// Left of the date on a Message that joined the open Thread.
const NEW: &str = "new";
const NEW_WIDTH: u16 = 3;
/// The Star left of the date, and the blank after it.
pub const STAR_WIDTH: u16 = 2;

/// A row of a header, in the order they stand.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HeaderRow {
    From,
    To,
    /// In the Preview alone: a stack has it on its border.
    Subject,
    Attachments,
    Labels,
}

impl HeaderRow {
    const ALL: [Self; 5] = [
        Self::From,
        Self::To,
        Self::Subject,
        Self::Attachments,
        Self::Labels,
    ];

    /// The rows of `message`'s header; drawing, heights and clicks all go by it.
    fn of(message: &Message, stacked: bool) -> impl Iterator<Item = Self> {
        Self::ALL.into_iter().filter(move |row| match row {
            Self::From | Self::To => true,
            Self::Subject => !stacked,
            Self::Attachments => !message.attachments.is_empty(),
            Self::Labels => !message.labels.is_empty(),
        })
    }

    /// The one at `index`; `None` past the last.
    pub fn at(message: &Message, stacked: bool, index: usize) -> Option<Self> {
        Self::of(message, stacked).nth(index)
    }
}

/// The header rows over a body in the Preview, with the rule under them.
pub fn rows(message: Option<&Message>) -> usize {
    message.map_or(FIELDS, |message| HeaderRow::of(message, false).count()) + 1
}

/// A stack's header rows, ending in a blank one.
pub fn stack_rows(message: &Message) -> usize {
    HeaderRow::of(message, true).count() + 1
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

/// The fields of `message`'s header: each one's label, padded so the values
/// line up, its value and the value's style.
pub fn fields<'a>(theme: &Theme, message: &'a Message) -> [(&'static str, &'a str, Style); 3] {
    [
        ("From    ", &message.from, theme.sender_of(message)),
        ("To      ", &message.to, theme.sender),
        ("Subject ", &message.subject, theme.subject),
    ]
}

/// Draws the header row `index` of `message` in `row`, the date at the right
/// of the first unless it is too narrow for both. `stacked` is `new` or not
/// in a stack, `None` in the Preview; `hints` go on the attachments.
pub fn draw(
    theme: &Theme,
    buf: &mut Buffer,
    row: Rect,
    (message, index): (&Message, usize),
    (stacked, hints): (Option<bool>, Option<&HintKeys>),
) {
    let [from, to, subject] = fields(theme, message);
    match HeaderRow::at(message, stacked.is_some(), index) {
        Some(HeaderRow::From) => {
            let row = dated(theme, buf, row, message, stacked == Some(true));
            labelled(theme, buf, row, from);
        }
        Some(HeaderRow::To) => labelled(theme, buf, row, to),
        Some(HeaderRow::Subject) => labelled(theme, buf, row, subject),
        Some(HeaderRow::Attachments) => attachments(theme, buf, row, message, hints),
        Some(HeaderRow::Labels) => labels(theme, buf, row, message),
        None => {}
    }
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
    (label, value, style): (&str, &str, Style),
) {
    buf.set_stringn(row.x, row.y, label, usize::from(row.width), theme.field);
    truncate::draw(buf, value_area(row), value, style);
}

fn labels(theme: &Theme, buf: &mut Buffer, row: Rect, message: &Message) {
    let width = usize::from(row.width);
    buf.set_stringn(row.x, row.y, "Labels  ", width, theme.field);
    let (area, names) = (value_area(row), message.labels.iter());
    let chips = Fitted::of(names.clone(), Names::Full, area.width);
    chips.draw(theme, buf, (message.account, names), (area, false));
}

/// The icon in the label column, and the attachments where values go.
fn attachments(
    theme: &Theme,
    buf: &mut Buffer,
    row: Rect,
    message: &Message,
    hints: Option<&HintKeys>,
) {
    if row.is_empty() {
        return;
    }

    buf.set_stringn(row.x, row.y, theme.icons.attachment(), 1, theme.field);
    attachment_line::draw(theme, buf, value_area(row), &message.attachments, hints);
}
