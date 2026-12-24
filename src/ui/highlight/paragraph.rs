use crate::ui::{
    highlight::passage::{self, Passage},
    scene::{glyph::Glyph, page::Page, place::Place},
};

/// The paragraph of `page` around `row`: the rows up to a blank one each way,
/// or a field of the header; `None` on a blank row.
pub fn at(page: &Page<'_>, row: usize) -> Option<Passage> {
    let unit = page.unit(row);
    let inked = |row: &usize| page.read(*row, |glyphs| !glyphs.iter().all(Glyph::blank));
    let first = (unit.start..=row).rev().take_while(inked).last()?;
    let last = (row..unit.end).take_while(inked).last()?;
    let start = page.read(first, |glyphs| {
        let glyph = glyphs.into_iter().find(|glyph| !glyph.blank())?;
        Some(glyph.columns.start)
    })?;

    let end = page.read(last, |glyphs| {
        let glyph = glyphs.into_iter().rfind(|glyph| !glyph.blank())?;
        Some(glyph.columns.start)
    })?;

    let start = Place {
        row: first,
        column: start,
    };

    let end = Place {
        row: last,
        column: end,
    };

    Some(passage::between(page, (start, end)))
}
