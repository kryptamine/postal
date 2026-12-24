use crate::ui::react::{click::Took, clicks::Clicks, mouse::Pressed};

#[derive(Default)]
pub struct Pointer {
    pub pressed: Option<Pressed>,
    pub clicks: Clicks,
    /// By the first of the presses `clicks` counts.
    pub took: Option<Took>,
}

impl Pointer {
    /// A press before now begins no click, drag or double click any more.
    pub fn forget(&mut self) {
        *self = Self::default();
    }
}
