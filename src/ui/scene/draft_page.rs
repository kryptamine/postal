use std::{cell::OnceCell, ops::Range};

use ratatui::{buffer::Buffer, layout::Rect, text::Line, widgets::Widget};

use crate::{
    render::unwrapped::Unwrapped,
    ui::drafts::draft_pane::{Written, wrapped},
    ui::preview::message_header::LABEL_WIDTH,
    ui::scene::row::Row,
};

pub struct DraftPage<'a> {
    written: Written<'a>,
    /// The first row of each line written, then the count of rows.
    starts: Vec<usize>,
    width: u16,
    /// Of every row, once one is asked for: only a copy does.
    gaps: OnceCell<Vec<Option<usize>>>,
}

impl<'a> DraftPage<'a> {
    pub fn new(written: Written<'a>, width: u16) -> Self {
        let mut starts = vec![0];
        let mut end = 0;
        for line in &written.lines {
            end += wrapped(line.clone()).line_count(width);
            starts.push(end);
        }

        Self {
            written,
            starts,
            width,
            gaps: OnceCell::new(),
        }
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

    /// The spaces the pane's wrapping left out before `row`; `None` when a
    /// line written starts there.
    pub fn gap(&self, row: usize) -> Option<usize> {
        let gaps = self.gaps.get_or_init(|| {
            let lines = self.written.lines.iter().zip(&self.starts);
            let ends = self.starts.iter().skip(1);
            let lines = lines
                .zip(ends)
                .map(|((line, start), end)| (line, end - start));
            lines
                .flat_map(|(line, rows)| gaps(line, rows, self.width))
                .collect()
        });

        gaps.get(row).copied().flatten()
    }

    pub fn draw(&self, buf: &mut Buffer, area: Rect, row: usize) {
        let (line, under) = self.line(row);
        if let Some(line) = self.written.lines.get(line) {
            let under = u16::try_from(under).unwrap_or(u16::MAX);
            wrapped(line.clone()).scroll((under, 0)).render(area, buf);
        }
    }
}

/// The gap before each of the `rows` rows `line` wraps to, read off all of
/// them drawn at once: each drawing wraps the line anew.
fn gaps(line: &Line<'_>, rows: usize, width: u16) -> Vec<Option<usize>> {
    if rows < 2 {
        return vec![None; rows];
    }

    let area = Rect::new(0, 0, width, u16::try_from(rows).unwrap_or(u16::MAX));
    let mut buf = Buffer::empty(area);
    wrapped(line.clone()).render(area, &mut buf);
    // The pane draws no tab or other control character.
    let written: String = line.to_string().replace(char::is_control, "");
    let mut whole: Option<Unwrapped<'_>> = None;
    let mut gaps: Vec<Option<usize>> = Vec::with_capacity(rows);
    for cells in buf.content().chunks(usize::from(width.max(1))) {
        let plain = Row::Plain(0..usize::MAX);
        let shown: String = plain.glyphs(cells).map(|glyph| glyph.symbol).collect();
        let on = whole.as_mut().and_then(|whole| whole.take(&shown));
        // The spaces a row starts with it shows itself.
        gaps.push(on.map(|on| on.spaces.saturating_sub(on.indent)));
        if gaps.len() == 1 {
            whole = Unwrapped::after(&written, &shown);
        }
    }

    gaps.resize(rows, None);
    gaps
}
