use std::ops::Range;

use ratatui::{buffer::Buffer, layout::Rect};

use crate::ui::{
    input::step::Step,
    scene::{
        draft_page::DraftPage, glyph::Glyph, message_page::MessagePage, place::Place, row::Row,
    },
    state::toast::Toast,
};

/// A mail as rows of text, those scrolled out of the window too.
pub struct Page<'a> {
    pub kind: Kind<'a>,
    pub width: u16,
}

pub enum Kind<'a> {
    Message(MessagePage<'a>),
    Draft(DraftPage<'a>),
}

impl Page<'_> {
    pub fn rows(&self) -> usize {
        match &self.kind {
            Kind::Message(page) => page.rows(),
            Kind::Draft(page) => page.rows(),
        }
    }

    /// The rows a paragraph at `row` may take: a field of the header, or all
    /// of the body.
    pub fn unit(&self, row: usize) -> Range<usize> {
        match &self.kind {
            Kind::Message(page) => page.unit(row),
            Kind::Draft(page) => page.unit(row),
        }
    }

    pub fn row(&self, row: usize) -> Row<'_> {
        match &self.kind {
            Kind::Message(page) => page.row(row, self.width),
            Kind::Draft(page) => page.row(row),
        }
    }

    /// The columns of row `row` before it goes on from the one above; 0 when
    /// it does not. This does not allocate.
    pub fn indent(&self, row: usize) -> usize {
        match self.row(row) {
            Row::Styled(line) => line.goes_on.map_or(0, |on| on.indent),
            Row::Plain(_) => 0,
        }
    }

    /// The spaces between row `row` and the one above, which Postal broke
    /// apart; `None` when the mail did.
    pub fn gap(&self, row: usize) -> Option<usize> {
        match (self.row(row), &self.kind) {
            (Row::Styled(line), _) => line.goes_on.map(|on| on.spaces),
            (Row::Plain(_), Kind::Draft(page)) => page.gap(row),
            (Row::Plain(_), Kind::Message(_)) => None,
        }
    }

    /// Hands `read` the glyphs of row `row`, drawn off the screen. A row of
    /// nothing but borders has none, unlike a blank one.
    pub fn read<R>(&self, row: usize, read: impl FnOnce(Vec<Glyph<'_>>) -> R) -> R {
        let area = Rect::new(0, 0, self.width, 1);
        let mut buf = Buffer::empty(area);
        match &self.kind {
            Kind::Message(page) => page.draw(&mut buf, area, row),
            Kind::Draft(page) => page.draw(&mut buf, area, row),
        }

        let row = self.row(row);
        let mut glyphs: Vec<Glyph<'_>> = row.glyphs(buf.content()).collect();
        let bordered = matches!(row, Row::Styled(_)) && glyphs.iter().any(|glyph| !glyph.text);
        if bordered && glyphs.iter().all(Glyph::blank) {
            glyphs.clear();
        }

        read(glyphs)
    }

    /// What a click at `at` opens; `None` where it opens nothing.
    pub fn opens(&self, at: Place) -> Option<Result<Step, Toast>> {
        match &self.kind {
            Kind::Message(page) => page.opens(at, self.width),
            Kind::Draft(_) => None,
        }
    }
}
