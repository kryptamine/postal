use std::{ops::Range, sync::Arc};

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
    link: Option<Arc<str>>,
}

impl Run {
    fn push(&mut self, row: usize, glyphs: &[Glyph<'_>]) {
        for glyph in glyphs {
            self.glyphs.push(Placed {
                offset: self.text.len(),
                row,
                columns: glyph.columns.clone(),
                link: glyph.link.cloned(),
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

    fn url(&self, place: Place) -> Option<Range<usize>> {
        let offset = self.at(place)?.offset;
        urls::places(&self.text).find(|url| url.contains(&offset))
    }

    /// Whether `url`, over several rows, is one URL that wrapped: the link
    /// there names it, or shows nothing else, as one that counts clicks does.
    fn wrapped(&self, url: Range<usize>, place: Place) -> bool {
        let Some(link) = self.at(place).and_then(|at| at.link.as_ref()) else {
            return true;
        };

        let shown = self.text.get(url).unwrap_or_default();
        let ends = self.glyphs.iter().map(|at| at.offset).skip(1);
        let ends = ends.chain([self.text.len()]);
        let linked = self.glyphs.iter().zip(ends);
        let linked = linked.filter(|(at, _)| at.link.as_ref() == Some(link));
        let linked: String = linked
            .filter_map(|(at, end)| self.text.get(at.offset..end))
            .collect();
        link.contains(shown) || linked == shown && shown.matches("://").count() == 1
    }
}

/// The word of `page` at `place`: the whole URL there, over the rows it
/// wraps to, else what stands between spaces, quotes and brackets.
pub fn at(page: &Page<'_>, place: Place) -> Option<Passage> {
    let joined = joined(page, place.row);
    let whole = joined.url(place);
    if let Some(url) = whole.filter(|url| joined.wrapped(url.clone(), place)) {
        return joined.passage(url);
    }

    let mut row = Run::default();
    page.read(place.row, |glyphs| row.push(place.row, &glyphs));
    let word = || word_at(&row.text, row.at(place)?.offset);
    row.passage(row.url(place).or_else(word)?)
}

/// Row `row` with the rows a URL there may have wrapped from and to.
fn joined(page: &Page<'_>, row: usize) -> Run {
    let unit = page.unit(row);
    let mut first = row;
    while first > unit.start && wraps(page, first - 1) {
        first -= 1;
    }

    let mut last = row;
    while last + 1 < unit.end && wraps(page, last) {
        last += 1;
    }

    let mut run = Run::default();
    for row in first..=last {
        page.read(row, |glyphs| run.push(row, inked(&glyphs)));
    }

    run
}

/// Whether the word that ends row `row` may go on in the next.
fn wraps(page: &Page<'_>, row: usize) -> bool {
    page.read(row, |glyphs| {
        page.read(row + 1, |next| {
            joins(inked(&glyphs), inked(&next), page.width)
        })
    })
}

/// The glyphs of a row without the blanks at its ends and the `>` that every
/// row of a quoted line repeats.
fn inked<'a, 'b>(glyphs: &'b [Glyph<'a>]) -> &'b [Glyph<'a>] {
    let start = glyphs.iter().position(|g| !g.blank() && g.symbol != ">");
    let end = glyphs.iter().rposition(|g| !g.blank());
    let inked = start
        .zip(end)
        .and_then(|(start, end)| glyphs.get(start..=end));
    inked.unwrap_or_default()
}

/// Whether both ends are of one link, or the word alone fills `row` to the
/// pane's `width`.
fn joins(row: &[Glyph<'_>], next: &[Glyph<'_>], width: u16) -> bool {
    let (Some(last), Some(first)) = (row.last(), next.first()) else {
        return false;
    };

    match (&last.link, &first.link) {
        (Some(link), Some(next)) => link == next,
        (None, None) => last.columns.end == usize::from(width) && !row.iter().any(Glyph::blank),
        _ => false,
    }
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
