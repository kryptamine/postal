use std::{iter, ops::Range};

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

/// The text of `page` from `start` to `end`, in the lines the mail has it,
/// without the rows of nothing but borders.
pub fn between(page: &Page<'_>, (start, end): (Place, Place)) -> Passage {
    let mut lines: Vec<String> = Vec::new();
    for row in start.row..=end.row.min(page.rows().saturating_sub(1)) {
        let read = page.read(row, |glyphs| {
            let columns = columns(page, (start, end), row);
            let taken = taken(glyphs.iter(), &columns).unwrap_or(0..0);
            let line = glyphs.iter().filter(|glyph| glyph.touches(&taken));
            let line = line.map(|glyph| glyph.symbol).collect::<String>();
            (!glyphs.is_empty()).then_some(line)
        });

        let Some(read) = read else {
            continue;
        };

        match (page.goes_on(row), lines.last_mut()) {
            (Some(_), Some(_)) if read.is_empty() => {}
            (Some(on), Some(line)) => {
                // A drag that starts past the end of a row takes no break.
                let spaces = if line.is_empty() { 0 } else { on.spaces };
                line.extend(iter::repeat_n(' ', spaces));
                line.push_str(&read);
            }
            _ => lines.push(read),
        }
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
