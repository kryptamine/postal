/// How a row goes on from the one above it, where Postal broke a line of the
/// mail to fit the pane.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct GoesOn {
    /// The spaces the break took the place of; 0 inside a word.
    pub spaces: usize,
    /// The columns before the line goes on: the `>` a quote repeats, an
    /// indent, a border.
    pub indent: usize,
}
