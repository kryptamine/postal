use crate::render::goes_on::GoesOn;

/// A line before html2text wrapped it, less what the rows taken off it
/// showed.
#[derive(Clone, Copy)]
pub struct Unwrapped<'a>(&'a str);

impl<'a> Unwrapped<'a> {
    /// `line` past its first row; `None` when `row` is not that. A row of
    /// nothing but a quote's prefix is a blank line, and starts no other.
    pub fn after(line: &'a str, row: &str) -> Option<Self> {
        let rest = line.strip_prefix(row.trim_end())?;
        let blank = row.trim_start_matches(['>', ' ']).is_empty();
        (!blank || rest.trim_start().is_empty()).then_some(Self(rest))
    }

    /// Takes the next row off the line; `None` when `row` does not go on
    /// with it.
    pub fn take(&mut self, row: &str) -> Option<GoesOn> {
        // A break drops spaces; a wide one of CJK text may start the row.
        [self.0.trim_start_matches(' '), self.0.trim_start()]
            .into_iter()
            .find_map(|rest| self.matched(rest, row.trim_end()))
    }

    fn matched(&mut self, rest: &'a str, row: &str) -> Option<GoesOn> {
        let dropped = self.0.strip_suffix(rest)?;
        let repeated = row.bytes().take_while(|b| b"> ".contains(b)).count();
        let (indent, rest) = (0..=repeated)
            .filter_map(|indent| Some((indent, row.get(indent..)?)))
            .filter(|(_, text)| !text.is_empty())
            .find_map(|(indent, text)| Some((indent, rest.strip_prefix(text)?)))?;
        self.0 = rest;
        Some(GoesOn {
            spaces: dropped.chars().count(),
            indent,
        })
    }
}
