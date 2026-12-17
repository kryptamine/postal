use crossterm::event::KeyEvent;

use crate::{
    ui::exit::Exit,
    ui::input::keymap::{self, Action},
    ui::input::step::Step,
    ui::popup::layer::Layer,
    ui::state::mode::Mode,
    ui::state::toast::Toast,
};

/// What a key in the top layer leaves to the screen.
pub enum Act {
    Stay,
    Help,
    /// The layer closes, then the event loop takes the step.
    Close(Step),
    Step(Step),
    /// Another layer opens over this one.
    Open(Box<Layer>),
    Toast(Toast),
}

impl Act {
    /// What a key every layer shares does; `Stay` for any other.
    pub fn shared(key: KeyEvent, mode: Mode) -> Self {
        match keymap::action(key, mode) {
            Some(Action::Help) => Self::Help,
            Some(Action::Quit) => Self::Step(Step::Exit(Exit::Quit)),
            _ => Self::Stay,
        }
    }
}
