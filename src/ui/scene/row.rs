use std::{iter, ops::Range};

use ratatui::buffer::Cell;
use unicode_width::UnicodeWidthStr;

use crate::{render::marks::Marks, render::styled_line::StyledLine, ui::scene::glyph::Glyph};

/// A row of a mail, which tells the mail's own text in the cells it is drawn
/// in from what is around it.
pub enum Row<'a> {
    /// The text is in these columns, beside a label or a date.
    Plain(Range<usize>),
    /// The text is all but the borders the mail draws.
    Styled(&'a StyledLine),
}

impl Row<'_> {
    /// Its glyphs in `cells`. This does not allocate: a frame reads them too.
    pub fn glyphs<'a>(&'a self, cells: &'a [Cell]) -> impl Iterator<Item = Glyph<'a>> {
        iter::successors(self.glyph(cells, 0), |glyph| {
            self.glyph(cells, glyph.columns.end)
        })
    }

    /// The glyph that starts at `column` of `cells`.
    pub fn glyph<'a>(&'a self, cells: &'a [Cell], column: usize) -> Option<Glyph<'a>> {
        let symbol = cells.get(column)?.symbol();
        let (text, link) = match self {
            Self::Plain(columns) => (columns.contains(&column), None),
            Self::Styled(line) => line.segment_at(column).map_or((true, None), |segment| {
                (!segment.marks.has(Marks::FRAME), segment.link)
            }),
        };

        Some(Glyph {
            symbol: if text { symbol } else { " " },
            text,
            // The cell after a wide glyph is part of it.
            columns: column..column + symbol.width().max(1),
            link,
        })
    }
}
