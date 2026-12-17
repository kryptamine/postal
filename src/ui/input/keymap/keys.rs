use crossterm::event::KeyEvent;

use crate::{
    ui::input::keymap::{Binding, bound::Bound},
    ui::state::mode::Mode,
};

/// The keys of the panes or of one layer, as the hint line and the `?` popup
/// show them and `action` reads them.
pub struct Keys<A: 'static>(&'static [Bound<A>]);

impl<A: Copy> Keys<A> {
    /// Fails to compile, in a `const`, on a key or an alias without its
    /// action: it would do nothing, silently.
    pub const fn new(rows: &'static [Bound<A>]) -> Self {
        let mut i = 0;
        while i < rows.len() {
            assert!(rows[i].paired());
            i += 1;
        }

        Self(rows)
    }

    pub fn bindings(&self) -> impl Iterator<Item = &'static Binding> + Clone + use<A> {
        self.0.iter().map(|row| &row.binding)
    }

    /// What the first row acting in `mode` that binds `key` does.
    pub fn action(&self, key: KeyEvent, mode: Mode) -> Option<A> {
        self.0
            .iter()
            .filter(|row| row.acts_in(mode))
            .find_map(|row| row.action(key))
    }
}
