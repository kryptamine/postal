use crate::ui::react::{clicks::Clicks, mouse::Pressed};

#[derive(Default)]
pub struct Pointer {
    pub pressed: Option<Pressed>,
    pub clicks: Clicks,
}

impl Pointer {
    /// A press before now begins no click, drag or double click any more.
    pub fn forget(&mut self) {
        *self = Self::default();
    }
}
