use super::Reported;
use crate::{
    domain::message_flags::MessageFlags, domain::new_message::NewMessage, domain::uid::Uid,
};

/// What one resync learnt over the cached rows, written in one transaction.
pub struct Changes {
    pub reported: Reported,
    pub new: Vec<NewMessage>,
    /// Old mail the Cache lacked, below its newest: none of it an arrival.
    pub missed: Vec<NewMessage>,
    pub expunged: Vec<Uid>,
    /// A UID not in the Cache is ignored.
    pub flags: Vec<(Uid, MessageFlags)>,
}
