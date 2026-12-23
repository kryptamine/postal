use crate::domain::stable_hash::stable_hash;

/// A Message's root, hashed: the first `Message-ID` of `References`, else
/// of `In-Reply-To`, else its own. Names a Thread without `X-GM-THRID` (ADR 0009).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct RootId(u64);

impl RootId {
    /// Of the `Message-ID` `id`, without its angle brackets.
    pub fn of(id: &[u8]) -> Self {
        Self(stable_hash(id.iter().copied()))
    }

    pub const fn new(id: u64) -> Self {
        Self(id)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}
