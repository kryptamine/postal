use crate::account::contacts::READS_CONTACTS;

/// One tab of Settings.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Accounts,
    Icons,
    Notify,
    Name,
    Send,
    Mailto,
    Mouse,
    Contacts,
    Update,
    Secrets,
}

impl Section {
    /// In the order the tabs show; Contacts only where it can be read.
    pub const ALL: &'static [Self] = if READS_CONTACTS {
        &[
            Self::Accounts,
            Self::Icons,
            Self::Notify,
            Self::Name,
            Self::Send,
            Self::Mailto,
            Self::Mouse,
            Self::Contacts,
            Self::Update,
            Self::Secrets,
        ]
    } else {
        &[
            Self::Accounts,
            Self::Icons,
            Self::Notify,
            Self::Name,
            Self::Send,
            Self::Mailto,
            Self::Mouse,
            Self::Update,
            Self::Secrets,
        ]
    };

    pub const fn label(self) -> &'static str {
        match self {
            Self::Accounts => "Accounts",
            Self::Icons => "Icons",
            Self::Notify => "Notify",
            Self::Name => "Name",
            Self::Send => "Send",
            Self::Secrets => "Secrets",
            Self::Mailto => "Mailto",
            Self::Mouse => "Mouse",
            Self::Contacts => "Contacts",
            Self::Update => "Update",
        }
    }

    pub const fn about(self) -> &'static str {
        match self {
            Self::Accounts => "the Accounts Postal signs in to, each with its Signature",
            Self::Icons => "Nerd Font glyphs or plain symbols, and the senders' avatars",
            Self::Notify => "when new mail in an Inbox raises a desktop notification",
            Self::Name => "your name in the From line of the Messages you send",
            Self::Send => "how a Draft's body is sent, and how long u can take it back",
            Self::Secrets => "where the passwords and tokens of the Accounts are kept",
            Self::Mailto => "whether a mailto: link in another app opens in Postal",
            Self::Mouse => "whether the mouse scrolls and opens links, or is the terminal's",
            Self::Contacts => "whether the people in macOS Contacts are Correspondents",
            Self::Update => "what Postal does once a newer Release is out",
        }
    }

    /// The tab after this one, or before it, round the ends.
    pub fn next(self, forward: bool) -> Self {
        let count = Self::ALL.len();
        let at = Self::ALL.iter().position(|&s| s == self).unwrap_or(0);
        let step = if forward { 1 } else { count - 1 };
        Self::ALL[(at + step) % count]
    }
}
