use crossterm::event::KeyEvent;
use ratatui::{Frame, layout::Rect};

use crate::{
    account::config::ComposeFormat,
    compose::accounts::Accounts,
    render::mail_look::MailLook,
    ui::drafts::draft_pane::DraftPane,
    ui::drafts::draft_preview::DraftPreview,
    ui::frame::layout::text_area,
    ui::frame::theme::Theme,
    ui::input::keymap::{Binding, Hint, Key, Keys, listed},
    ui::input::step::{Drafting, Step},
    ui::popup::layer_act::Act,
    ui::preview::previews::Previews,
    ui::state::mode::Mode,
};

#[derive(Clone, Copy)]
pub enum DraftKey {
    Send,
    Edit,
    /// Closes the preview, the Draft kept in Local Drafts.
    Keep,
    Discard,
    /// The HTML of a Markdown Draft as sent, or its text.
    SwitchView,
    /// Closes an Outbox Message, shown read-only.
    Close,
}

const DRAFT: &[Mode] = &[Mode::Draft];

pub const KEYS: Keys<DraftKey> = Keys::new(&[
    listed(
        Binding {
            group: "Draft",
            modes: DRAFT,
            signed_out: false,
            keys: &[Key::Char("y")],
            aliases: &[],
            description: "send the Draft",
            hint: Some(Hint {
                keys: "y",
                description: "send",
            }),
        },
        &[DraftKey::Send],
    ),
    listed(
        Binding {
            group: "Draft",
            modes: DRAFT,
            signed_out: false,
            keys: &[Key::Char("e")],
            aliases: &[],
            description: "edit it again",
            hint: Some(Hint {
                keys: "e",
                description: "edit",
            }),
        },
        &[DraftKey::Edit],
    ),
    listed(
        Binding {
            group: "Draft",
            modes: DRAFT,
            signed_out: false,
            keys: &[Key::Char("q")],
            aliases: &[Key::Esc],
            description: "keep it in Local Drafts",
            hint: Some(Hint {
                keys: "q",
                description: "keep",
            }),
        },
        &[DraftKey::Keep],
    ),
    listed(
        Binding {
            group: "Draft",
            modes: DRAFT,
            signed_out: false,
            keys: &[Key::Char("d")],
            aliases: &[],
            description: "discard it; u brings it back",
            hint: Some(Hint {
                keys: "d",
                description: "discard",
            }),
        },
        &[DraftKey::Discard],
    ),
    listed(
        Binding {
            group: "Draft",
            modes: DRAFT,
            signed_out: false,
            keys: &[Key::Char("v")],
            aliases: &[],
            description: "a Markdown Draft's HTML as sent / its text",
            hint: None,
        },
        &[DraftKey::SwitchView],
    ),
    listed(
        Binding {
            group: "Outbox",
            modes: &[Mode::Queued],
            signed_out: false,
            keys: &[Key::Char("q")],
            aliases: &[Key::Esc],
            description: "back to Local Drafts",
            hint: Some(Hint {
                keys: "q",
                description: "back",
            }),
        },
        &[DraftKey::Close],
    ),
]);

pub fn key(preview: &mut DraftPreview, key: KeyEvent) -> Act {
    let mode = mode(preview);
    match KEYS.action(key, mode) {
        Some(DraftKey::Send) => Act::Step(Step::Draft(Drafting::Send)),
        Some(DraftKey::Edit) => Act::Step(Step::Draft(Drafting::Edit)),
        Some(DraftKey::Keep) => Act::Step(Step::Draft(Drafting::Keep)),
        Some(DraftKey::Discard) => Act::Step(Step::Draft(Drafting::Discard)),
        Some(DraftKey::SwitchView) => {
            preview.view = preview.view.other();
            preview.scroll = 0;
            Act::Stay
        }
        Some(DraftKey::Close) => Act::Close(Step::Stay),
        None => Act::shared(key, mode),
    }
}

pub const fn mode(preview: &DraftPreview) -> Mode {
    if preview.queued {
        Mode::Queued
    } else {
        Mode::Draft
    }
}

pub fn draw(
    preview: &mut DraftPreview,
    frame: &mut Frame,
    theme: &Theme,
    accounts: Accounts,
    body: Rect,
) {
    let pane = pane(preview, theme, accounts, body);
    preview.scroll = pane.draw(body, frame.buffer_mut());
}

pub fn pane<'a>(
    preview: &'a DraftPreview,
    theme: &'a Theme,
    accounts: Accounts,
    body: Rect,
) -> DraftPane<'a> {
    let sender = preview.sender(accounts);
    let format = sender.as_ref().map_or_else(
        |_| ComposeFormat::default(),
        |&account| accounts.outgoing(account).config.compose_format,
    );
    DraftPane {
        theme,
        preview,
        // The `From` a Send adds.
        sender: sender.map(|account| accounts.outgoing(account).from().to_string()),
        rendered: preview.rendered(format, text_area(body).width),
    }
}

/// Asks `previews` to lay out the HTML the Draft's preview shows in
/// `body`, unless it is or is being at that width.
pub fn lay_out(
    preview: &mut DraftPreview,
    accounts: Accounts,
    body: Rect,
    previews: &Previews,
    look: MailLook,
) {
    let Ok(account) = preview.sender(accounts) else {
        return;
    };

    let format = accounts.outgoing(account).config.compose_format;
    if let Some(job) = preview.wanted(format, text_area(body).width, look) {
        previews.lay_out(account, job);
    }
}
