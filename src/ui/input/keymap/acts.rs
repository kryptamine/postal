use crate::ui::state::mode::Mode;

/// Where a row's keys act, set against the modes whose help lists it: the
/// Query has no help of its own, so the list's names its keys.
pub enum Acts {
    Listed,
    AlsoIn(&'static [Mode]),
    OnlyIn(&'static [Mode]),
}
