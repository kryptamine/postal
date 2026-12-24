use crate::ui::state::mode::Mode;

/// What the mouse does, as the `?` popup lists it; no key can be bound to it.
pub struct Gesture {
    pub modes: &'static [Mode],
    pub name: &'static str,
    pub description: &'static str,
}

pub const GESTURES: &[Gesture] = &[
    Gesture {
        modes: &[
            Mode::List,
            Mode::Reading,
            Mode::Draft,
            Mode::LocalDrafts,
            Mode::Queued,
            Mode::Settings,
        ],
        name: "wheel",
        description: "scroll what is under the pointer",
    },
    Gesture {
        modes: &[Mode::List],
        name: "click",
        description: "select a Thread",
    },
    Gesture {
        modes: &[Mode::Reading],
        name: "click",
        description: "unfold a Message",
    },
    Gesture {
        modes: &[Mode::List, Mode::Reading],
        name: "click",
        description: "open a link or an attachment",
    },
    Gesture {
        modes: &[Mode::LocalDrafts],
        name: "click",
        description: "select a row",
    },
    Gesture {
        modes: &[Mode::Settings],
        name: "click",
        description: "take a tab or a row; outside, close Settings",
    },
    Gesture {
        modes: &[Mode::List],
        name: "2 clicks",
        description: "read the Thread, as Enter does",
    },
    Gesture {
        modes: &[Mode::LocalDrafts],
        name: "2 clicks",
        description: "open the Draft or the Outbox Message",
    },
    Gesture {
        modes: &[Mode::List, Mode::Reading, Mode::Draft, Mode::Queued],
        name: "drag",
        description: "highlight text and copy it",
    },
    Gesture {
        modes: &[Mode::List, Mode::Reading, Mode::Draft, Mode::Queued],
        name: "2, 3 clicks",
        description: "copy a mail's word or paragraph",
    },
];
