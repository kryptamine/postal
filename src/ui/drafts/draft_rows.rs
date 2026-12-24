use std::{borrow::Cow, ops::Range};

use ratatui::{buffer::Buffer, layout::Rect};

use crate::{render::styled_line::StyledLine, ui::frame::theme::Theme};

/// A Draft as the rows its pane shows, those scrolled out of it too.
pub struct DraftRows<'a> {
    pub theme: &'a Theme,
    /// What went wrong, then the header's fields, a blank row after each.
    pub head: Vec<StyledLine>,
    /// Which of the head's rows are fields; those before say what went wrong.
    pub fields: Range<usize>,
    pub body: Cow<'a, [StyledLine]>,
}

impl DraftRows<'_> {
    pub fn count(&self) -> usize {
        self.head.len() + self.body.len()
    }

    pub fn line(&self, row: usize) -> Option<&StyledLine> {
        self.head
            .get(row)
            .or_else(|| self.body.get(row.checked_sub(self.head.len())?))
    }

    /// The rows a paragraph at `row` may take: a field, or all of what stands
    /// before the fields or after them.
    pub fn unit(&self, row: usize) -> Range<usize> {
        if row < self.fields.start {
            return 0..self.fields.start;
        }

        if row >= self.fields.end {
            return self.fields.end..self.count();
        }

        let goes_on = |&row: &usize| self.line(row).is_some_and(|line| line.goes_on.is_some());
        let first = (self.fields.start..=row).rev().find(|row| !goes_on(row));
        let end = (row + 1..self.fields.end).find(|row| !goes_on(row));
        first.unwrap_or(row)..end.unwrap_or(self.fields.end)
    }

    /// Draws `row` in `area`, a row of the screen.
    pub fn draw(&self, buf: &mut Buffer, area: Rect, row: usize) {
        let Some(line) = self.line(row) else {
            return;
        };

        let mut x = area.x;
        for segment in line.segments() {
            let room = usize::from(area.right().saturating_sub(x));
            let style = if row < self.fields.start {
                self.theme.error
            } else {
                self.theme.painted(segment.marks, segment.paint)
            };

            x = buf.set_stringn(x, area.y, segment.text, room, style).0;
        }
    }
}
