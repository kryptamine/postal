use crossterm::event::KeyEvent;

use crate::{
    compose::recipients::Recipients,
    ui::input::field::{self, Change, Stroke},
    ui::input::keymap::Outside,
    ui::input::keymap::{
        Action, Binding, By, Direction, Hint, Key, Keys, Move, Scroll, acts::Acts, bound::Bound,
        listed,
    },
    ui::input::wanted::Purpose,
    ui::state::mode::Mode,
};

const LIST: &[Mode] = &[Mode::List];
const READING: &[Mode] = &[Mode::Reading];
const QUERY: &[Mode] = &[Mode::Query];
const TYPING: &[Mode] = &[Mode::Query, Mode::Menu];
const MENU: &[Mode] = &[Mode::Menu];
const BOTH: &[Mode] = &[Mode::List, Mode::Reading];
const ANY: &[Mode] = &[
    Mode::List,
    Mode::Reading,
    Mode::Draft,
    Mode::LocalDrafts,
    Mode::Queued,
    Mode::Settings,
];

const fn scroll(direction: Direction, by: By) -> Action {
    Action::Scroll(Scroll { direction, by })
}

const DOWN_UP: &[Key] = &[Key::Down, Key::Up];
const HOME_END: &[Key] = &[Key::Home, Key::End];
const PAGE: &[Key] = &[Key::Ctrl("d"), Key::Ctrl("u")];
const PAGE_KEYS: &[Key] = &[Key::PageDown, Key::PageUp];
const HALF_PAGE: &[Action] = &[
    scroll(Direction::Down, By::HalfPage),
    scroll(Direction::Up, By::HalfPage),
];
const MOVE: &[Action] = &[Action::Move(Move::Down), Action::Move(Move::Up)];

/// The panes' keymap and the keys every layer shares.
pub const PANES: Keys<Action> = Keys::new(&[
    listed(
        Binding {
            group: "Navigate",
            modes: LIST,
            signed_out: false,
            keys: &[Key::Char("j"), Key::Char("k")],
            aliases: DOWN_UP,
            description: "next / previous message",
            hint: Some(Hint {
                keys: "j/k",
                description: "move",
            }),
        },
        MOVE,
    ),
    listed(
        Binding {
            group: "Navigate",
            modes: LIST,
            signed_out: false,
            keys: &[Key::Char("g"), Key::Char("G")],
            aliases: HOME_END,
            description: "first / last message",
            hint: None,
        },
        &[Action::Move(Move::First), Action::Move(Move::Last)],
    ),
    listed(
        Binding {
            group: "Read",
            modes: READING,
            signed_out: false,
            keys: &[Key::Char("j"), Key::Char("k")],
            aliases: DOWN_UP,
            description: "scroll",
            hint: Some(Hint {
                keys: "j/k",
                description: "scroll",
            }),
        },
        &[
            scroll(Direction::Down, By::Line),
            scroll(Direction::Up, By::Line),
        ],
    ),
    listed(
        Binding {
            group: "Read",
            modes: READING,
            signed_out: false,
            keys: &[Key::Char("g"), Key::Char("G")],
            aliases: HOME_END,
            description: "top / bottom",
            hint: None,
        },
        &[
            scroll(Direction::Up, By::End),
            scroll(Direction::Down, By::End),
        ],
    ),
    listed(
        Binding {
            group: "Read",
            modes: READING,
            signed_out: false,
            keys: PAGE,
            aliases: PAGE_KEYS,
            description: "scroll half a page",
            hint: Some(Hint {
                keys: "^d/^u",
                description: "page",
            }),
        },
        HALF_PAGE,
    ),
    listed(
        Binding {
            group: "Read",
            modes: READING,
            signed_out: false,
            keys: &[Key::Char("n"), Key::Char("p")],
            aliases: &[],
            description: "next / previous message",
            hint: Some(Hint {
                keys: "n/p",
                description: "next",
            }),
        },
        &[Action::Step(Direction::Down), Action::Step(Direction::Up)],
    ),
    listed(
        Binding {
            group: "Read",
            modes: READING,
            signed_out: false,
            keys: &[Key::Enter],
            aliases: &[Key::Space],
            description: "fold / unfold message",
            hint: Some(Hint {
                keys: "enter",
                description: "fold",
            }),
        },
        &[Action::Fold],
    ),
    listed(
        Binding {
            group: "Read",
            modes: READING,
            signed_out: false,
            keys: &[Key::Char("|")],
            aliases: &[],
            description: "open in pager",
            hint: Some(Hint {
                keys: "|",
                description: "pager",
            }),
        },
        &[Action::Open(Outside::Pager)],
    ),
    listed(
        Binding {
            group: "Read",
            modes: READING,
            signed_out: false,
            keys: &[Key::Char("q"), Key::Esc],
            aliases: &[Key::Char("h"), Key::Left],
            description: "back to list",
            hint: Some(Hint {
                keys: "q",
                description: "back",
            }),
        },
        &[Action::Back, Action::Back],
    ),
    Bound {
        binding: Binding {
            group: "Message",
            modes: LIST,
            signed_out: false,
            keys: PAGE,
            aliases: PAGE_KEYS,
            description: "scroll preview",
            hint: Some(Hint {
                keys: "^d/^u",
                description: "scroll",
            }),
        },
        actions: HALF_PAGE,
        acts: Acts::AlsoIn(TYPING),
    },
    listed(
        Binding {
            group: "Message",
            modes: LIST,
            signed_out: false,
            keys: &[Key::Enter],
            aliases: &[Key::Char("l")],
            description: "read full screen",
            hint: Some(Hint {
                keys: "enter",
                description: "read",
            }),
        },
        &[Action::Read],
    ),
    listed(
        Binding {
            group: "Message",
            modes: LIST,
            signed_out: false,
            keys: &[Key::Char("|")],
            aliases: &[],
            description: "open in pager",
            hint: None,
        },
        &[Action::Open(Outside::Pager)],
    ),
    listed(
        Binding {
            group: "Message",
            modes: BOTH,
            signed_out: false,
            keys: &[Key::Char("E")],
            aliases: &[],
            description: "open in editor",
            hint: None,
        },
        &[Action::Open(Outside::Editor)],
    ),
    listed(
        Binding {
            group: "Message",
            modes: BOTH,
            signed_out: false,
            keys: &[Key::Char("B")],
            aliases: &[],
            description: "open in browser",
            hint: None,
        },
        &[Action::Original],
    ),
    listed(
        Binding {
            group: "Message",
            modes: LIST,
            signed_out: false,
            keys: &[Key::Char("J"), Key::Char("K")],
            aliases: &[],
            description: "select several",
            hint: None,
        },
        &[Action::Stretch(Move::Down), Action::Stretch(Move::Up)],
    ),
    listed(
        Binding {
            group: "Message",
            modes: LIST,
            signed_out: false,
            keys: &[Key::Char("U")],
            aliases: &[],
            description: "mark unread",
            hint: None,
        },
        &[Action::MarkUnread],
    ),
    listed(
        Binding {
            group: "Message",
            modes: READING,
            signed_out: false,
            keys: &[Key::Char("U")],
            aliases: &[],
            description: "mark unread",
            hint: None,
        },
        &[Action::MarkUnread],
    ),
    listed(
        Binding {
            group: "Message",
            modes: BOTH,
            signed_out: false,
            keys: &[Key::Char("*")],
            aliases: &[],
            description: "star / unstar",
            hint: None,
        },
        &[Action::Star],
    ),
    listed(
        Binding {
            group: "Message",
            modes: BOTH,
            signed_out: false,
            keys: &[Key::Backspace],
            aliases: &[],
            description: "delete (in Trash: forever)",
            hint: None,
        },
        &[Action::Delete],
    ),
    listed(
        Binding {
            group: "Message",
            modes: BOTH,
            signed_out: false,
            keys: &[Key::Char("e")],
            aliases: &[],
            description: "archive",
            hint: None,
        },
        &[Action::Archive],
    ),
    listed(
        Binding {
            group: "Message",
            modes: BOTH,
            signed_out: false,
            keys: &[Key::Char("m")],
            aliases: &[],
            description: "move to folder",
            hint: None,
        },
        &[Action::MoveTo],
    ),
    listed(
        Binding {
            group: "Message",
            modes: BOTH,
            signed_out: false,
            keys: &[Key::Char("t")],
            aliases: &[],
            description: "add / remove labels",
            hint: Some(Hint {
                keys: "t",
                description: "label",
            }),
        },
        &[Action::Label],
    ),
    listed(
        Binding {
            group: "Message",
            modes: BOTH,
            signed_out: false,
            keys: &[Key::Char("u")],
            aliases: &[],
            description: "undo",
            hint: None,
        },
        &[Action::Undo],
    ),
    listed(
        Binding {
            group: "Message",
            modes: BOTH,
            signed_out: false,
            keys: &[Key::Char("c")],
            aliases: &[],
            description: "new message",
            hint: None,
        },
        &[Action::Compose],
    ),
    listed(
        Binding {
            group: "Message",
            modes: BOTH,
            signed_out: false,
            keys: &[Key::Char("r")],
            aliases: &[],
            description: "reply",
            hint: None,
        },
        &[Action::Reply(Recipients::Sender)],
    ),
    listed(
        Binding {
            group: "Message",
            modes: BOTH,
            signed_out: false,
            keys: &[Key::Char("R")],
            aliases: &[],
            description: "reply to all",
            hint: None,
        },
        &[Action::Reply(Recipients::All)],
    ),
    listed(
        Binding {
            group: "Message",
            modes: BOTH,
            signed_out: false,
            keys: &[Key::Char("F")],
            aliases: &[],
            description: "forward",
            hint: Some(Hint {
                keys: "F",
                description: "forward",
            }),
        },
        &[Action::Forward],
    ),
    listed(
        Binding {
            group: "Message",
            modes: BOTH,
            signed_out: false,
            keys: &[Key::Char("a"), Key::Char("s")],
            aliases: &[],
            description: "open / save attachment",
            hint: None,
        },
        &[
            Action::Attachments(Purpose::Open),
            Action::Attachments(Purpose::Save),
        ],
    ),
    listed(
        Binding {
            group: "Links",
            modes: BOTH,
            signed_out: false,
            keys: &[Key::Char("o")],
            aliases: &[],
            description: "open link",
            hint: Some(Hint {
                keys: "o",
                description: "links",
            }),
        },
        &[Action::Links],
    ),
    listed(
        Binding {
            group: "View",
            modes: BOTH,
            signed_out: false,
            keys: &[Key::Char("v")],
            aliases: &[],
            description: "switch HTML / text view",
            hint: None,
        },
        &[Action::SwitchView],
    ),
    listed(
        Binding {
            group: "View",
            modes: BOTH,
            signed_out: false,
            keys: &[Key::Char("z")],
            aliases: &[],
            description: "show / hide quoted text",
            hint: None,
        },
        &[Action::SwitchQuoted],
    ),
    listed(
        Binding {
            group: "App",
            modes: BOTH,
            signed_out: true,
            keys: &[Key::Char("L")],
            aliases: &[],
            description: "sign in again",
            hint: Some(Hint {
                keys: "L",
                description: "sign in",
            }),
        },
        &[Action::SignIn],
    ),
    listed(
        Binding {
            group: "App",
            modes: BOTH,
            signed_out: false,
            keys: &[Key::Ctrl("r")],
            aliases: &[],
            description: "check for new mail",
            hint: None,
        },
        &[Action::Refresh],
    ),
    listed(
        Binding {
            group: "App",
            modes: BOTH,
            signed_out: false,
            keys: &[Key::Char(",")],
            aliases: &[],
            description: "settings",
            hint: None,
        },
        &[Action::Settings],
    ),
    listed(
        Binding {
            group: "App",
            modes: BOTH,
            signed_out: false,
            keys: &[Key::Char("I")],
            aliases: &[],
            description: "install new release",
            hint: None,
        },
        &[Action::Release],
    ),
    listed(
        Binding {
            group: "App",
            modes: ANY,
            signed_out: false,
            keys: &[Key::Char("?")],
            aliases: &[],
            description: "help",
            hint: None,
        },
        &[Action::Help],
    ),
    listed(
        Binding {
            group: "App",
            modes: LIST,
            signed_out: false,
            keys: &[Key::Char("q")],
            aliases: &[Key::Ctrl("c")],
            description: "quit",
            hint: Some(Hint {
                keys: "q",
                description: "quit",
            }),
        },
        &[Action::Quit],
    ),
    Bound {
        binding: Binding {
            group: "App",
            modes: &[
                Mode::Reading,
                Mode::Draft,
                Mode::LocalDrafts,
                Mode::Queued,
                Mode::Settings,
            ],
            signed_out: false,
            keys: &[Key::Ctrl("c")],
            aliases: &[],
            description: "quit",
            hint: None,
        },
        actions: &[Action::Quit],
        acts: Acts::AlsoIn(TYPING),
    },
    listed(
        Binding {
            group: "App",
            modes: READING,
            signed_out: false,
            keys: &[Key::Char("f")],
            aliases: &[],
            description: "switch folder",
            hint: None,
        },
        &[Action::Folders],
    ),
    listed(
        Binding {
            group: "Search",
            modes: LIST,
            signed_out: false,
            keys: &[Key::Char("/")],
            aliases: &[],
            description: "search",
            hint: Some(Hint {
                keys: "/",
                description: "search",
            }),
        },
        &[Action::Search],
    ),
    Bound {
        binding: Binding {
            group: "Search",
            modes: LIST,
            signed_out: false,
            keys: &[Key::Ctrl("j"), Key::Ctrl("k")],
            aliases: DOWN_UP,
            description: "next / previous result",
            hint: None,
        },
        actions: MOVE,
        acts: Acts::OnlyIn(QUERY),
    },
    Bound {
        binding: Binding {
            group: "Search",
            modes: LIST,
            signed_out: false,
            keys: &[Key::Tab, Key::BackTab],
            aliases: &[],
            description: "next / previous suggestion",
            hint: None,
        },
        actions: &[
            Action::Complete(Direction::Down),
            Action::Complete(Direction::Up),
        ],
        acts: Acts::OnlyIn(TYPING),
    },
    Bound {
        binding: Binding {
            group: "Search",
            modes: LIST,
            signed_out: false,
            keys: &[Key::Char("j"), Key::Char("k")],
            aliases: DOWN_UP,
            description: "next / previous suggestion",
            hint: None,
        },
        actions: &[
            Action::Complete(Direction::Down),
            Action::Complete(Direction::Up),
        ],
        acts: Acts::OnlyIn(MENU),
    },
    Bound {
        binding: Binding {
            group: "Search",
            modes: LIST,
            signed_out: false,
            keys: &[Key::Enter],
            aliases: &[],
            description: "use suggestion",
            hint: None,
        },
        actions: &[Action::Accept],
        acts: Acts::OnlyIn(MENU),
    },
    Bound {
        binding: Binding {
            group: "Search",
            modes: LIST,
            signed_out: false,
            keys: &[Key::Enter],
            aliases: &[],
            description: "go to results",
            hint: None,
        },
        actions: &[Action::KeepQuery],
        acts: Acts::OnlyIn(QUERY),
    },
    Bound {
        binding: Binding {
            group: "Search",
            modes: LIST,
            signed_out: false,
            keys: &[Key::Esc],
            aliases: &[],
            description: "cancel search or selection",
            hint: None,
        },
        actions: &[Action::EndSearch],
        acts: Acts::AlsoIn(TYPING),
    },
    listed(
        Binding {
            group: "Folders",
            modes: LIST,
            signed_out: false,
            keys: &[Key::Char("f")],
            aliases: &[],
            description: "switch folder",
            hint: Some(Hint {
                keys: "f",
                description: "folders",
            }),
        },
        &[Action::Folders],
    ),
]);

/// The first row acting in `mode` that binds `key`; while the Query is
/// typed, any other character goes into it, and `Ctrl-U` clears it.
pub fn action(key: KeyEvent, mode: Mode) -> Option<Action> {
    let change = match field::stroke(key) {
        Some(Stroke::Change(change)) if mode.typing() => Some(change),
        _ => None,
    };
    // Clearing the Query wins over `^u` scrolling the Preview.
    if matches!(change, Some(Change::Clear)) {
        return Some(Action::Edit(Change::Clear));
    }

    PANES.action(key, mode).or_else(|| change.map(Action::Edit))
}
