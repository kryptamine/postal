use std::ops::Range;

use crate::ui::{
    highlight::columns,
    scene::{glyph::Glyph, page::Page, place::Place},
};

/// Text taken from a mail, and where it stands there.
pub struct Passage {
    pub start: Place,
    pub end: Place,
    pub text: String,
}

/// The text of `page` from `start` to `end`, a line to a row as shown,
/// without the rows of nothing but borders.
pub fn between(page: &Page<'_>, (start, end): (Place, Place)) -> Passage {
    let mut lines = Vec::new();
    for row in start.row..=end.row.min(page.rows().saturating_sub(1)) {
        lines.extend(page.read(row, |glyphs| {
            let taken = taken(glyphs.iter(), &columns((start, end), row)).unwrap_or(0..0);
            let line = glyphs.iter().filter(|glyph| glyph.touches(&taken));
            let line = line.map(|glyph| glyph.symbol).collect::<String>();
            (!glyphs.is_empty()).then_some(line)
        }));
    }

    Passage {
        start,
        end,
        text: lines.join("\n"),
    }
}

/// The columns a Highlight over `columns` takes of a row: from its first text
/// there, past a border before it, to the last glyph that is no blank.
pub fn taken<'a, G: std::borrow::Borrow<Glyph<'a>>>(
    glyphs: impl Iterator<Item = G>,
    columns: &Range<usize>,
) -> Option<Range<usize>> {
    let (mut start, mut end) = (None, None);
    for glyph in glyphs {
        let glyph = glyph.borrow();
        if !glyph.touches(columns) || start.is_none() && !glyph.text {
            continue;
        }

        start = start.or(Some(glyph.columns.start));
        if !glyph.blank() {
            end = Some(glyph.columns.end);
        }
    }

    Some(start?..end?)
}
