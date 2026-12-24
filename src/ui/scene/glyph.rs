use std::{ops::Range, sync::Arc};

/// A glyph of a row as shown; one that is not text of the mail, such as a
/// border, is a blank.
pub struct Glyph<'a> {
    pub symbol: &'a str,
    pub text: bool,
    pub columns: Range<usize>,
    pub link: Option<&'a Arc<str>>,
}

impl Glyph<'_> {
    pub fn blank(&self) -> bool {
        self.symbol.trim().is_empty()
    }

    /// Whether any of its cells is one of `columns`.
    pub const fn touches(&self, columns: &Range<usize>) -> bool {
        self.columns.start < columns.end && columns.start < self.columns.end
    }
}
