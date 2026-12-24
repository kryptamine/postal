use std::ops::Range;

use crate::{
    render::urls,
    ui::highlight::passage::Passage,
    ui::scene::{glyph::Glyph, page::Page, place::Place},
};

const BRACKETS: &[(char, char)] = &[('(', ')'), ('[', ']'), ('{', '}'), ('<', '>')];

/// Glyphs of a page one after the other, with the text they make.
#[derive(Default)]
struct Run {
    text: String,
    glyphs: Vec<Placed>,
}

struct Placed {
    /// Where it starts in the text of its `Run`.
    offset: usize,
    row: usize,
    columns: Range<usize>,
}

impl Run {
    fn push<'g>(&mut self, row: usize, glyphs: impl Iterator<Item = &'g Glyph<'g>>) {
        for glyph in glyphs {
            self.glyphs.push(Placed {
                offset: self.text.len(),
                row,
                columns: glyph.columns.clone(),
            });

            self.text.push_str(glyph.symbol);
        }
    }

    fn at(&self, place: Place) -> Option<&Placed> {
        let mut glyphs = self.glyphs.iter();
        glyphs.find(|at| at.row == place.row && at.columns.contains(&place.column))
    }

    fn passage(&self, range: Range<usize>) -> Option<Passage> {
        let place = |at: &Placed| Place {
            row: at.row,
            column: at.columns.start,
        };

        let inside = |at: &&Placed| range.contains(&at.offset);
        Some(Passage {
            start: place(self.glyphs.iter().find(inside)?),
            end: place(self.glyphs.iter().rfind(inside)?),
            text: self.text.get(range)?.to_owned(),
        })
    }
}

/// The word of `page` at `place`, over the rows it wraps to: the whole URL
/// there, else what stands between spaces, quotes and brackets.
pub fn at(page: &Page<'_>, place: Place) -> Option<Passage> {
    let run = joined(page, place.row);
    let offset = run.at(place)?.offset;
    let url = urls::places(&run.text).find(|url| url.contains(&offset));
    run.passage(url.or_else(|| word_at(&run.text, offset))?)
}

/// Row `row` with those before and after it that a break inside a word parts.
fn joined(page: &Page<'_>, row: usize) -> Run {
    let inside = |row: usize| page.goes_on(row).is_some_and(|on| on.spaces == 0);
    let first = (0..=row).rev().find(|&row| !inside(row)).unwrap_or(row);
    let after = (row + 1..page.rows()).take_while(|&row| inside(row));
    let last = after.last().unwrap_or(row);
    let mut run = Run::default();
    for row in first..=last {
        let goes_on = page.goes_on(row).filter(|_| row > first);
        let indent = goes_on.map_or(0, |on| on.indent);
        page.read(row, |glyphs| {
            let end = glyphs.iter().rposition(|glyph| !glyph.blank());
            let shown = glyphs.iter().take(end.map_or(0, |end| end + 1));
            run.push(row, shown.filter(|glyph| glyph.columns.start >= indent));
        });
    }

    run
}

/// The word around the byte `at` of `text`, without the full stop or comma
/// after it; `None` on what separates words.
fn word_at(text: &str, at: usize) -> Option<Range<usize>> {
    let word = around(text, at, |at, c| separates(text, at, c))?;
    let kept = text.get(word.clone())?.trim_end_matches(['.', ',']).len();
    Some(word.start..word.start + kept).filter(|word| !word.is_empty())
}

/// Whether `c`, at the byte `at` of `text`, is a space, a bracket or a
/// quote; the apostrophe in `don't` is none.
fn separates(text: &str, at: usize, c: char) -> bool {
    if matches!(c, '\'' | '’') {
        let (before, after) = text.split_at(at);
        let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        return !(letter(before.chars().next_back()) && letter(after.chars().nth(1)));
    }

    c.is_whitespace()
        || matches!(c, '"' | '`' | '“' | '”' | '„' | '‘' | '«' | '»' | '‹' | '›')
        || BRACKETS
            .iter()
            .any(|&(open, close)| c == open || c == close)
}

/// The characters around the byte `at` of `text` up to one that `ends` says
/// ends them; `None` when the one there does.
fn around(text: &str, at: usize, ends: impl Fn(usize, char) -> bool) -> Option<Range<usize>> {
    let mut start = 0;
    for (offset, c) in text.char_indices() {
        if !ends(offset, c) {
            continue;
        }

        if offset >= at {
            return (offset > at).then_some(start..offset);
        }

        start = offset + c.len_utf8();
    }

    Some(start..text.len())
}
