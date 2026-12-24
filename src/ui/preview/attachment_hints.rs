use crossterm::event::KeyEvent;

use crate::{
    domain::body_key::BodyKey,
    domain::message::Message,
    domain::per_account::AccountId,
    ui::input::wanted::{Purpose, Wanted},
    ui::preview::hint_keys::{HintKeys, Typed},
    ui::preview::hinted_on::HintedOn,
    ui::state::toast::Toast,
};

/// Hint mode on one Message's attachment line: a label before each
/// attachment, and typing one picks it.
pub struct AttachmentHints {
    account: AccountId,
    body_key: BodyKey,
    /// Each attachment, in the line's order.
    wanted: Vec<Wanted>,
    keys: HintKeys,
    pub hinted_on: HintedOn,
}

/// What one key does in hint mode; every key ends it but a label's first
/// letter.
pub enum Picked {
    Partial,
    Wanted(Wanted),
    Cancel,
}

impl AttachmentHints {
    /// Hint mode on `message`'s attachments, or the Toast saying why not.
    pub fn on(message: &Message, purpose: Purpose, hinted_on: HintedOn) -> Result<Self, Toast> {
        if message.attachments.is_empty() {
            return Err(Toast::new("no attachments"));
        }

        let wanted = message
            .attachments
            .iter()
            .enumerate()
            .map(|attachment| Wanted::of(message, attachment, purpose))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            account: message.account,
            body_key: message.body_key,
            keys: HintKeys::new(wanted.len()),
            wanted,
            hinted_on,
        })
    }

    /// The labels of `message`'s attachment line, when it is the one hinted.
    pub fn labels(&self, message: &Message) -> Option<&HintKeys> {
        (message.account == self.account && message.body_key == self.body_key).then_some(&self.keys)
    }

    pub fn key(&mut self, key: KeyEvent) -> Picked {
        match self.keys.key(key) {
            Typed::Partial => Picked::Partial,
            Typed::Cancel => Picked::Cancel,
            Typed::Picked(index) => Picked::Wanted(self.wanted.swap_remove(index)),
        }
    }
}
