use crate::ui::input::keymap::Direction;

/// How far something scrolls, in rows.
#[derive(Clone, Copy)]
pub struct Travel {
    pub direction: Direction,
    pub rows: usize,
}

impl Travel {
    /// Where a pane at row `top` scrolls to; past the last page, for it to clamp.
    pub const fn from(self, top: usize) -> usize {
        match self.direction {
            Direction::Down => top.saturating_add(self.rows),
            Direction::Up => top.saturating_sub(self.rows),
        }
    }
}
