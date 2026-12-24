use std::path::PathBuf;

use crate::{domain::body_key::BodyKey, domain::per_account::AccountId};

/// The mail a Highlight is in, and where that shows.
#[derive(Clone, PartialEq, Eq)]
pub enum Within {
    Preview(AccountId, BodyKey),
    Reading(AccountId, BodyKey),
    /// The Draft or Outbox Message open over the panes.
    Draft {
        path: PathBuf,
        /// From its HTML, whose rows are not those of its text.
        laid_out: bool,
    },
}
