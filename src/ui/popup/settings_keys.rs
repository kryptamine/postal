use crate::{
    ui::input::keymap::{Binding, Hint, Key, Keys, listed},
    ui::state::mode::Mode,
};

#[derive(Clone, Copy)]
pub enum SettingsKey {
    Down,
    Up,
    NextTab,
    PreviousTab,
    Change,
    Unlink,
    SignIn,
    Close,
}

const SETTINGS: &[Mode] = &[Mode::Settings];

pub const KEYS: Keys<SettingsKey> = Keys::new(&[
    listed(
        Binding {
            group: "Settings",
            modes: SETTINGS,
            signed_out: false,
            keys: &[Key::Char("j"), Key::Char("k")],
            aliases: &[Key::Down, Key::Up],
            description: "next / previous",
            hint: Some(Hint {
                keys: "j/k",
                description: "move",
            }),
        },
        &[SettingsKey::Down, SettingsKey::Up],
    ),
    listed(
        Binding {
            group: "Settings",
            modes: SETTINGS,
            signed_out: false,
            keys: &[Key::Tab, Key::BackTab],
            aliases: &[Key::Char("l"), Key::Char("h")],
            description: "next / previous section",
            hint: Some(Hint {
                keys: "tab",
                description: "section",
            }),
        },
        &[SettingsKey::NextTab, SettingsKey::PreviousTab],
    ),
    // As more aliases they would widen the column, and cut the descriptions
    // of a narrow popup.
    listed(
        Binding {
            group: "Settings",
            modes: SETTINGS,
            signed_out: false,
            keys: &[Key::Right, Key::Left],
            aliases: &[],
            description: "next / previous section",
            hint: None,
        },
        &[SettingsKey::NextTab, SettingsKey::PreviousTab],
    ),
    listed(
        Binding {
            group: "Settings",
            modes: SETTINGS,
            signed_out: false,
            keys: &[Key::Enter],
            aliases: &[],
            description: "apply the value, edit a Signature, the Name or a command, add an Account",
            hint: Some(Hint {
                keys: "Enter",
                description: "change",
            }),
        },
        &[SettingsKey::Change],
    ),
    listed(
        Binding {
            group: "Settings",
            modes: SETTINGS,
            signed_out: false,
            keys: &[Key::Char("d")],
            aliases: &[Key::Backspace],
            description: "unlink the Account",
            // Only the Accounts tab unlinks: the popup's own footer says so there.
            hint: None,
        },
        &[SettingsKey::Unlink],
    ),
    listed(
        Binding {
            group: "Settings",
            modes: SETTINGS,
            signed_out: false,
            keys: &[Key::Char("L")],
            aliases: &[],
            description: "sign the Account in again",
            // Only the Accounts tab signs in: the popup's own footer says so there.
            hint: None,
        },
        &[SettingsKey::SignIn],
    ),
    listed(
        Binding {
            group: "Settings",
            modes: SETTINGS,
            signed_out: false,
            keys: &[Key::Char("q")],
            aliases: &[Key::Esc, Key::Char(",")],
            description: "back to the Message List",
            hint: Some(Hint {
                keys: "q",
                description: "back",
            }),
        },
        &[SettingsKey::Close],
    ),
]);
