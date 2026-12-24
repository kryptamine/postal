use std::ops::Range;

use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};

use crate::ui::{
    drafts::draft_pane::{Written, wrapped},
    preview::message_header::LABEL_WIDTH,
    scene::row::Row,
};

/// A Draft as its pane wraps it.
pub struct DraftPage<'a> {
    written: Written<'a>,
    /// The first row of each line written, then the count of rows.
    starts: Vec<usize>,
}

impl<'a> DraftPage<'a> {
    pub fn new(written: Written<'a>, width: u16) -> Self {
        let mut starts = vec![0];
        let mut end = 0;
        for line in &written.lines {
            end += wrapped(line.clone()).line_count(width);
            starts.push(end);
        }

        Self { written, starts }
    }

    pub fn rows(&self) -> usize {
        self.starts.last().copied().unwrap_or_default()
    }

    /// The line that `row` shows, and the rows of it above that one.
    fn line(&self, row: usize) -> (usize, usize) {
        let line = self.starts.partition_point(|&start| start <= row) - 1;
        (line, row - self.starts[line])
    }

    pub fn unit(&self, row: usize) -> Range<usize> {
        let fields = &self.written.fields;
        let (line, _) = self.line(row);
        if fields.contains(&line) {
            self.starts[line]..self.starts[line + 1]
        } else if line < fields.start {
            0..self.starts[fields.start]
        } else {
            self.starts[fields.end]..self.rows()
        }
    }

    pub fn row(&self, row: usize) -> Row<'_> {
        let (line, under) = self.line(row);
        let body = line.checked_sub(self.written.body);
        if let Some(line) = body.and_then(|line| self.written.rendered.get(line)) {
            return Row::Styled(line);
        }

        let labelled = self.written.fields.contains(&line) && under == 0;
        let label = if labelled {
            usize::from(LABEL_WIDTH)
        } else {
            0
        };
        Row::Plain(label..usize::MAX)
    }

    pub fn draw(&self, buf: &mut Buffer, area: Rect, row: usize) {
        let (line, under) = self.line(row);
        if let Some(line) = self.written.lines.get(line) {
            let under = u16::try_from(under).unwrap_or(u16::MAX);
            wrapped(line.clone()).scroll((under, 0)).render(area, buf);
        }
    }
}
