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
    /// Space-separated, asked for on the consent page.
    pub scope: &'static str,
    /// The scope IMAP and SMTP need; a consent screen may let the user untick it.
    pub mail_scope: &'static str,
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
    scope: "https://mail.google.com/ openid email",
    mail_scope: "https://mail.google.com/",
    // `prompt=consent` makes Google issue a refresh token on every login.
    consent: &[("access_type", "offline"), ("prompt", "consent")],
};
