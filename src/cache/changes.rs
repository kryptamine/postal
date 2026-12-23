use super::Reported;
use crate::{
    domain::message_flags::MessageFlags, domain::new_message::NewMessage, domain::uid::Uid,
};

/// What one resync learnt over the cached rows, written in one transaction.
pub struct Changes {
    pub reported: Reported,
    pub new: Vec<NewMessage>,
    pub expunged: Vec<Uid>,
    /// A UID not in the Cache is ignored.
    pub flags: Vec<(Uid, MessageFlags)>,
}

impl Changes {
    pub const fn update(
        reported: Reported,
        new: Vec<NewMessage>,
        expunged: Vec<Uid>,
        flags: Vec<(Uid, MessageFlags)>,
    ) -> Self {
        Self {
            reported,
            new,
            expunged,
            flags,
        }
    }
}
