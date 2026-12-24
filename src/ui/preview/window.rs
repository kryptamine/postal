/// The rows of a mail that its pane shows.
pub struct Window {
    pub header: usize,
    /// All the mail has, the header's too.
    pub rows: usize,
    /// The rows on top that its header keeps while the body scrolls.
    pub fixed: usize,
    /// The rows over its first, of the Messages above.
    pub above: usize,
    /// The rows of it scrolled out at the top.
    pub scrolled: usize,
}

impl Window {
    /// The row of the mail at row `row` of the pane, the fixed ones over
    /// those scrolled under them; `None` where it shows none.
    pub fn row_at(&self, row: usize) -> Option<usize> {
        if row < self.fixed {
            return Some(self.header - self.fixed + row);
        }

        let row = row.checked_sub(self.above)? + self.scrolled;
        (row < self.rows).then_some(row)
    }
}
