//! What the popups with a typed Query share: the box, the Query on its first
//! row, the rule under it, and the rows of the list below.

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Position, Rect},
    style::Style,
    symbols::line,
    widgets::StatefulWidget,
};

use crate::{
    ui::frame::{theme::Theme, titled_box::titled_box},
    ui::widgets::{input, popup_area::popup_area, scrollbar::scrollbar},
};

const PROMPT: &str = "> ";
const WIDTH: u16 = 48;
/// The border, the Query row and the rule under it.
const CHROME: u16 = 4;
/// Columns between the border and a row's text, each side.
const PADDING: u16 = 1;
/// The column the scrollbar takes, inside the right padding.
const BAR: u16 = 1;

/// Draws `popup` over `body`, the terminal's cursor after its Query.
pub fn show<W>(frame: &mut Frame, popup: W, body: Rect)
where
    W: StatefulWidget<State = Option<Position>>,
{
    let mut cursor = None;
    frame.render_stateful_widget(popup, body, &mut cursor);
    if let Some(cursor) = cursor {
        frame.set_cursor_position(cursor);
    }
}

/// Tall enough for `rows`, as `popup_area` allows.
pub fn popup(area: Rect, rows: usize) -> Rect {
    let rows = u16::try_from(rows.max(1)).unwrap_or(u16::MAX);
    popup_area(area, WIDTH, rows.saturating_add(CHROME))
}

pub const fn list(popup: Rect) -> Rect {
    let inner = inner(popup);
    Rect {
        y: inner.y + 2,
        height: inner.height.saturating_sub(2),
        ..inner
    }
}

/// How many of `rows` the popup over `area` shows at once.
pub fn fitting(area: Rect, rows: usize) -> usize {
    usize::from(list(popup(area, rows)).height)
}

/// Which row the popup over `area` has at `at`, the first shown being `top`;
/// `None` beside them. A row goes from border to border.
pub fn row_at(area: Rect, (top, rows): (usize, usize), at: Position) -> Option<usize> {
    let popup = popup(area, rows);
    let list = Rect {
        x: popup.x + 1,
        width: popup.width.saturating_sub(2),
        ..list(popup)
    };

    list.contains(at).then(|| top + usize::from(at.y - list.y))
}

pub struct QueryBox<'a> {
    pub theme: &'a Theme,
    pub popup: Rect,
}

impl QueryBox<'_> {
    /// Draws the box titled `title` and the Query; returns where the
    /// terminal's cursor goes, `None` with no room for it.
    pub fn draw(&self, buf: &mut Buffer, title: &str, query: &str) -> Option<Position> {
        let Self { theme, popup } = *self;
        titled_box(buf, popup, title, theme);
        if popup.height < 3 {
            return None;
        }

        let inner = inner(popup);
        let (x, _) = buf.set_stringn(inner.x, inner.y, PROMPT, inner.width.into(), theme.key);
        let typed = Rect::new(x, inner.y, inner.right().saturating_sub(x), 1);
        let cursor = input::draw(buf, typed, query, Style::new());

        let rule = Rect::new(popup.x, inner.y + 1, popup.width, 1);
        if rule.width >= 2 && rule.y < popup.bottom().saturating_sub(1) {
            let middle = line::HORIZONTAL.repeat(usize::from(rule.width.saturating_sub(2)));
            let joined = format!("{}{middle}{}", line::VERTICAL_RIGHT, line::VERTICAL_LEFT);
            buf.set_string(rule.x, rule.y, joined, theme.border);
        }

        cursor
    }

    /// Draws the rows shown of `rows`, `top` the first, each by `row` in its
    /// place and style, the `selected` one highlighted, and the scrollbar.
    pub fn draw_rows<T>(
        &self,
        buf: &mut Buffer,
        (top, selected): (usize, usize),
        rows: impl Iterator<Item = T> + Clone,
        mut row: impl FnMut(&mut Buffer, Rect, Style, T),
    ) {
        let Self { theme, popup } = *self;
        let list = list(popup);
        let fitting = usize::from(list.height);
        let total = rows.clone().count();
        let bar = if total > fitting { BAR } else { 0 };
        for ((index, shown), y) in rows.enumerate().skip(top).take(fitting).zip(list.y..) {
            let style = if index == selected {
                theme.chosen
            } else {
                Style::new()
            };

            let whole = Rect::new(popup.x + 1, y, popup.width.saturating_sub(2 + bar), 1);
            buf.set_style(whole, style);
            let place = Rect {
                y,
                height: 1,
                ..list
            };

            row(buf, place, style, shown);
        }

        // Leave a blank column between what is right-aligned and the thumb.
        let track = Rect::new(popup.right().saturating_sub(2), list.y, BAR, list.height);
        scrollbar(buf, track, (top, total), theme.muted);
    }
}

const fn inner(popup: Rect) -> Rect {
    Rect {
        x: popup.x.saturating_add(1 + PADDING),
        y: popup.y.saturating_add(1),
        width: popup.width.saturating_sub(2 + 2 * PADDING + BAR),
        height: popup.height.saturating_sub(2),
    }
}
