/// A cell of a mail: its row from the top of the header, wherever the mail
/// is scrolled to, and its column in the text.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub row: usize,
    pub column: usize,
}
