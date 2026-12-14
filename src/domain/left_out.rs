use std::fmt::{self, Display, Formatter};

use crate::domain::folder::Role;

/// The Threads matching a Query in Trash and Spam, which a Search leaves
/// out of its results and only counts.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct LeftOut {
    pub threads: usize,
    /// More matched than were counted.
    pub capped: bool,
    pub trash: bool,
    pub spam: bool,
}

impl LeftOut {
    /// No Thread in either Folder.
    pub const NONE: Self = Self {
        threads: 0,
        capped: false,
        trash: false,
        spam: false,
    };

    /// The operators that make a Query read the Folders holding them.
    pub const fn operators(&self) -> &'static str {
        match (self.trash, self.spam) {
            (true, true) => "in:trash in:spam",
            (false, true) => "in:spam",
            _ => "in:trash",
        }
    }
}

/// `3 more in Trash and Spam`, naming only the Folders that hold one.
impl Display for LeftOut {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let (trash, spam) = (Role::Trash.label(), Role::Spam.label());
        let plus = if self.capped { "+" } else { "" };
        write!(f, "{}{plus} more in ", self.threads)?;
        match (self.trash, self.spam) {
            (true, true) => write!(f, "{trash} and {spam}"),
            (false, true) => f.write_str(spam),
            _ => f.write_str(trash),
        }
    }
}
