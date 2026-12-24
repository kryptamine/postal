use crate::{
    ui::input::keymap::{Binding, GESTURES, Gesture, Key},
    ui::popup::layer,
    ui::state::mode::Mode,
};

/// A row of the `?` popup.
#[derive(Clone, Copy)]
pub enum HelpRow {
    Keys(&'static Binding),
    Mouse(&'static Gesture),
}

/// The rows listed in `mode` now: the keys', then the mouse's.
pub fn rows(mode: Mode, signed_out: bool) -> impl Iterator<Item = HelpRow> + Clone {
    let mouse = GESTURES.iter().filter(move |g| g.modes.contains(&mode));
    layer::bindings(mode, signed_out)
        .map(HelpRow::Keys)
        .chain(mouse.map(HelpRow::Mouse))
}

impl HelpRow {
    pub const fn group(self) -> &'static str {
        match self {
            Self::Keys(binding) => binding.group,
            Self::Mouse(_) => "Mouse",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Keys(binding) => binding.description,
            Self::Mouse(gesture) => gesture.description,
        }
    }

    /// Calls `part` with each piece of what the first column names.
    pub fn spell(self, mut part: impl FnMut(&'static str)) {
        match self {
            Self::Keys(binding) => Key::spell(binding.keys, part),
            Self::Mouse(gesture) => part(gesture.name),
        }
    }

    /// As `spell`, of the second column.
    pub fn spell_aliases(self, part: impl FnMut(&'static str)) {
        if let Self::Keys(binding) = self {
            Key::spell(binding.aliases, part);
        }
    }
}
