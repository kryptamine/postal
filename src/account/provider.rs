use crate::account::{method::Method, oauth::client, written::written};

written! {
    /// Where an Account's mail lives, and so how it signs in.
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
    pub enum Provider {
        #[default]
        Google = "google",
        Microsoft = "microsoft",
        ICloud = "icloud",
        /// Any IMAP/SMTP server, its hosts written in the Account's tables.
        Other = "other",
    }
}

impl Provider {
    pub const ALL: [Self; 4] = [Self::Google, Self::Microsoft, Self::ICloud, Self::Other];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Google => "Google (Gmail)",
            Self::Microsoft => "Microsoft (Outlook, Microsoft 365)",
            Self::ICloud => "iCloud",
            Self::Other => "Other (IMAP)",
        }
    }

    /// The service the user signs in to, as the sign-in steps name it.
    pub const fn service(self) -> &'static str {
        match self {
            Self::Google => "Google",
            Self::Microsoft => "Microsoft",
            Self::ICloud => "iCloud",
            Self::Other => "IMAP",
        }
    }

    pub const fn method(self) -> Method {
        match self {
            Self::Google => Method::OAuth(&client::GOOGLE),
            Self::Microsoft => Method::OAuth(&client::MICROSOFT),
            Self::ICloud => Method::AppPassword,
            Self::Other => Method::Servers,
        }
    }
}
