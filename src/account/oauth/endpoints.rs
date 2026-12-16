use std::{borrow::Cow, time::Duration};

use serde::Deserialize;

use super::Client;

/// How long login waits for the browser when the config sets nothing.
const REDIRECT_TIMEOUT: Duration = Duration::from_secs(5 * 60);

/// Where the OAuth flow talks to a Provider, through Postal's client there.
#[derive(Clone)]
pub struct Endpoints {
    pub client: &'static Client,
    overrides: Overrides,
}

/// Undocumented `[oauth]`: only a test points Postal at a fake OAuth
/// `server`, which then serves every Provider's endpoints at `/auth`,
/// `/token` and `/revoke`.
#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Overrides {
    server: Option<String>,
    /// Seconds.
    redirect_timeout: Option<u64>,
}

impl Overrides {
    pub fn endpoints(&self, client: &'static Client) -> Endpoints {
        Endpoints {
            client,
            overrides: self.clone(),
        }
    }
}

impl Endpoints {
    pub fn authorization_url(&self) -> Cow<'static, str> {
        self.at(self.client.authorization_url, "auth")
    }

    pub fn token_url(&self) -> Cow<'static, str> {
        self.at(self.client.token_url, "token")
    }

    /// `None` where the Provider cannot revoke a token, whatever a test sets.
    pub fn revoke_url(&self) -> Option<Cow<'static, str>> {
        Some(self.at(self.client.revoke_url?, "revoke"))
    }

    fn at(&self, own: &'static str, path: &str) -> Cow<'static, str> {
        let server = self.overrides.server.as_ref();
        server.map_or_else(|| own.into(), |server| format!("{server}/{path}").into())
    }

    pub fn redirect_timeout(&self) -> Duration {
        let seconds = self.overrides.redirect_timeout;
        seconds.map_or(REDIRECT_TIMEOUT, Duration::from_secs)
    }
}
