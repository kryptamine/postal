use crate::{domain::flag::Flag, domain::uid::Uid};

/// One change of a flag the server has not acknowledged yet.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FlagChange {
    pub uid: Uid,
    pub flag: Flag,
    pub added: bool,
}
