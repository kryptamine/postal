use crossterm::event::KeyEvent;

use crate::{
    ui::input::keymap::{Binding, Key, acts::Acts},
    ui::state::mode::Mode,
};

/// A row of a keymap and what its keys do.
pub struct Bound<A: 'static> {
    pub binding: Binding,
    /// What `binding.keys[i]` does, and `binding.aliases[i]`; a lone one is
    /// every alias's.
    pub actions: &'static [A],
    pub acts: Acts,
}

impl<A: Copy> Bound<A> {
    /// Whether every key and alias has its action.
    pub const fn paired(&self) -> bool {
        let (aliases, actions) = (self.binding.aliases.len(), self.actions.len());
        self.binding.keys.len() == actions && (aliases == 0 || aliases == actions || actions == 1)
    }

    pub fn acts_in(&self, mode: Mode) -> bool {
        match self.acts {
            Acts::Listed => self.binding.modes.contains(&mode),
            Acts::AlsoIn(modes) => self.binding.modes.contains(&mode) || modes.contains(&mode),
            Acts::OnlyIn(modes) => modes.contains(&mode),
        }
    }

    pub fn action(&self, key: KeyEvent) -> Option<A> {
        let at = |keys: &[Key]| keys.iter().position(|k| k.matches(key));
        let i = at(self.binding.keys).or_else(|| at(self.binding.aliases))?;
        match self.actions {
            [only] => Some(*only),
            actions => actions.get(i).copied(),
        }
    }
}

/// Keys that act where they are listed.
pub const fn listed<A>(binding: Binding, actions: &'static [A]) -> Bound<A> {
    Bound {
        binding,
        actions,
        acts: Acts::Listed,
    }
}
