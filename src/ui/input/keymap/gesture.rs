use crate::ui::state::mode::Mode;

/// What the mouse does, as the `?` popup lists it; no key can be bound to it.
pub struct Gesture {
    pub modes: &'static [Mode],
    pub name: &'static str,
    pub description: &'static str,
}

pub const GESTURES: &[Gesture] = &[
    Gesture {
        modes: &[Mode::List, Mode::Reading, Mode::Draft, Mode::Queued],
        name: "wheel",
        description: "scroll what is under the pointer",
    },
    Gesture {
        modes: &[Mode::List, Mode::Reading],
        name: "click",
        description: "open a link or an attachment",
    },
    Gesture {
        modes: &[Mode::List, Mode::Reading, Mode::Draft, Mode::Queued],
        name: "drag",
        description: "highlight text and copy it",
    },
    Gesture {
        modes: &[Mode::List, Mode::Reading, Mode::Draft, Mode::Queued],
        name: "2, 3 clicks",
        description: "copy a word, a paragraph",
    },
];
