use crossterm::event::KeyEvent;
use ratatui::{
    Frame,
    layout::{Margin, Position, Rect},
};

use crate::{
    compose::accounts::Accounts,
    compose::local_draft::LocalDraft,
    ui::drafts::draft_preview::DraftPreview,
    ui::drafts::local_drafts::LocalDrafts,
    ui::drafts::local_drafts_pane::LocalDraftsPane,
    ui::frame::layout::text_area,
    ui::frame::theme::Theme,
    ui::input::keymap::{Binding, Hint, Key, Keys, listed},
    ui::input::step::{Drafting, Steer, Step},
    ui::popup::hit::Hit,
    ui::popup::layer_act::Act,
    ui::state::mode::Mode,
    ui::state::toast::Toast,
};

#[derive(Clone, Copy)]
pub enum LocalKey {
    Down,
    Up,
    /// A Draft's preview, or an Outbox Message read-only.
    Open,
    Discard,
    Undo,
    Close,
}

const LOCAL: &[Mode] = &[Mode::LocalDrafts];

pub const KEYS: Keys<LocalKey> = Keys::new(&[
    listed(
        Binding {
            group: "Local Drafts",
            modes: LOCAL,
            signed_out: false,
            keys: &[Key::Char("j"), Key::Char("k")],
            aliases: &[Key::Down, Key::Up],
            description: "next / previous",
            hint: Some(Hint {
                keys: "j/k",
                description: "move",
            }),
        },
        &[LocalKey::Down, LocalKey::Up],
    ),
    listed(
        Binding {
            group: "Local Drafts",
            modes: LOCAL,
            signed_out: false,
            keys: &[Key::Enter],
            aliases: &[],
            description: "open the Draft or the Outbox Message",
            hint: Some(Hint {
                keys: "Enter",
                description: "open",
            }),
        },
        &[LocalKey::Open],
    ),
    listed(
        Binding {
            group: "Local Drafts",
            modes: LOCAL,
            signed_out: false,
            keys: &[Key::Backspace],
            aliases: &[],
            description: "discard the Draft",
            hint: None,
        },
        &[LocalKey::Discard],
    ),
    listed(
        Binding {
            group: "Local Drafts",
            modes: LOCAL,
            signed_out: false,
            keys: &[Key::Char("u")],
            aliases: &[],
            description: "undo a discard",
            hint: None,
        },
        &[LocalKey::Undo],
    ),
    listed(
        Binding {
            group: "Local Drafts",
            modes: LOCAL,
            signed_out: false,
            keys: &[Key::Char("q")],
            aliases: &[Key::Esc],
            description: "back to the Message List",
            hint: Some(Hint {
                keys: "q",
                description: "back",
            }),
        },
        &[LocalKey::Close],
    ),
]);

pub fn key(local: &mut LocalDrafts, key: KeyEvent) -> Act {
    match KEYS.action(key, Mode::LocalDrafts) {
        Some(LocalKey::Down) => local.down(),
        Some(LocalKey::Up) => local.up(),
        Some(LocalKey::Open) => {
            return local.chosen().map_or(Act::Stay, open);
        }
        Some(LocalKey::Discard) => {
            if let Some(row) = local.chosen().filter(|row| !row.queued) {
                return Act::Step(Step::Draft(Drafting::DiscardFile(row.path.clone())));
            }
        }
        Some(LocalKey::Undo) => return Act::Step(Step::Steer(Steer::Undo)),
        Some(LocalKey::Close) => return Act::Close(Step::Stay),
        None => return Act::shared(key, Mode::LocalDrafts),
    }

    Act::Stay
}

pub fn draw(
    local: &mut LocalDrafts,
    frame: &mut Frame,
    theme: &Theme,
    accounts: Accounts,
    body: Rect,
) {
    local.settle(usize::from(text_area(body).height));
    let pane = LocalDraftsPane {
        theme,
        local,
        accounts,
    };

    frame.render_widget(pane, body);
}

/// The Draft or the Outbox Message of `local`, drawn over `body`, at `at`.
pub fn hit(local: &LocalDrafts, body: Rect, at: Position) -> Option<Hit> {
    // A row is highlighted from border to border.
    let list = body.inner(Margin::new(1, 1));
    if !list.contains(at) {
        return None;
    }

    let row = local.rows().get(local.top() + usize::from(at.y - list.y))?;
    Some(Hit::Draft(row.path.clone()))
}

/// The preview of a Draft, or of an Outbox Message.
pub fn open(row: &LocalDraft) -> Act {
    let path = row.path.clone();
    let read = if row.queued {
        DraftPreview::queued(path)
    } else {
        DraftPreview::read(path, None)
    };

    match read {
        Ok(preview) => Act::Open(Box::new(preview.into())),
        Err(error) => {
            tracing::error!("reading the Draft failed: {error}");
            Act::Toast(Toast::error("could not read the Draft"))
        }
    }
}
