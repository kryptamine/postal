use crate::account::provider::Provider;

/// Postal's own registration at a Provider's OAuth server, and what it asks
/// for there. See docs/adr/0003-embedded-oauth-client.md.
pub struct Client {
    pub provider: Provider,
    pub id: &'static str,
    /// `None` for a public client, which must send none.
    pub secret: Option<&'static str>,
    /// Read through `Endpoints`, which a test may point elsewhere.
    pub(super) authorization_url: &'static str,
    pub(super) token_url: &'static str,
    /// RFC 7009; `None` where the Provider has none for this client.
    pub(super) revoke_url: Option<&'static str>,
    /// Space-separated, asked for on the consent page.
    pub scope: &'static str,
    /// The scope IMAP and SMTP need; a consent screen may let the user untick it.
    pub mail_scope: &'static str,
    /// Asked for again on each refresh, where the server wants it.
    pub scope_on_refresh: bool,
    /// Added to the consent page's query.
    pub consent: &'static [(&'static str, &'static str)],
}

pub const GOOGLE: Client = Client {
    provider: Provider::Google,
    id: "442919188815-gkqj554vrqismnb0hgbouofsl31ad29n.apps.googleusercontent.com",
    // Google treats an installed app's client secret as public.
    secret: Some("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"),
    authorization_url: "https://accounts.google.com/o/oauth2/v2/auth",
    token_url: "https://oauth2.googleapis.com/token",
    revoke_url: Some("https://oauth2.googleapis.com/revoke"),
    scope: "https://mail.google.com/ openid email",
    mail_scope: "https://mail.google.com/",
    scope_on_refresh: false,
    // `prompt=consent` makes Google issue a refresh token on every login.
    consent: &[("access_type", "offline"), ("prompt", "consent")],
};

/// `common` takes work and school accounts and personal ones alike.
pub const MICROSOFT: Client = Client {
    provider: Provider::Microsoft,
    id: "4e0d827e-c4cb-4e4d-82ff-4e3a1ba5d8fd",
    secret: None,
    authorization_url: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
    token_url: "https://login.microsoftonline.com/common/oauth2/v2.0/token",
    revoke_url: None,
    scope: "https://outlook.office.com/IMAP.AccessAsUser.All \
            https://outlook.office.com/SMTP.Send offline_access openid email",
    mail_scope: "https://outlook.office.com/IMAP.AccessAsUser.All",
    scope_on_refresh: true,
    consent: &[("prompt", "select_account")],
};
