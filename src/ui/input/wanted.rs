use crate::{
    domain::attachment::Attachment, domain::body_key::BodyKey, domain::message::Message,
    domain::message_ref::MessageRef, domain::per_account::AccountId, ui::state::toast::Toast,
};

/// What a picked attachment is for.
#[derive(Clone, Copy)]
pub enum Purpose {
    /// In the program the desktop picks for it.
    Open,
    /// Into the download directory.
    Save,
}

pub struct Wanted {
    pub account: AccountId,
    pub message: MessageRef,
    pub body_key: BodyKey,
    /// Its place among its Message's attachments.
    pub index: usize,
    pub name: String,
    pub size: u64,
    pub purpose: Purpose,
}

impl Wanted {
    /// The attachment at `index` of `message`, or the Toast saying why it
    /// cannot be had.
    pub fn of(
        message: &Message,
        (index, attachment): (usize, Attachment<'_>),
        purpose: Purpose,
    ) -> Result<Self, Toast> {
        // One found only with its Thread has no UID here to fetch by.
        let Some(on_server) = message.on_server() else {
            return Err(Toast::new("open the Message from its Folder"));
        };

        Ok(Self {
            account: message.account,
            message: on_server,
            body_key: message.body_key,
            index,
            name: attachment.name.to_owned(),
            size: attachment.size,
            purpose,
        })
    }
}
