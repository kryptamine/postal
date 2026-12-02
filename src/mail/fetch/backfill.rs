use crate::{domain::folder_name::FolderName, domain::uid::Uid};

/// Messages per page of older ones the Message List asks for.
pub const PAGE: u32 = 500;

/// How a page of older Messages is coming along.
pub enum Backfill {
    /// `done` of `total` rows so far.
    Fetching { done: u32, total: u32 },
    /// The rows are in the Cache of `folder`. `nothing_below` is its oldest
    /// cached UID when the server has nothing older, or nothing a page can
    /// reach now.
    Paged {
        folder: FolderName,
        nothing_below: Option<Uid>,
    },
}
