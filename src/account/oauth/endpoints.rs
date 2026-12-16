use std::time::Duration;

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
/// server, which then stands in for every Provider's.
#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Overrides {
    authorization_url: Option<String>,
    token_url: Option<String>,
    revoke_url: Option<String>,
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
    pub fn authorization_url(&self) -> &str {
        let url = self.overrides.authorization_url.as_deref();
        url.unwrap_or(self.client.authorization_url)
    }

    pub fn token_url(&self) -> &str {
        let url = self.overrides.token_url.as_deref();
        url.unwrap_or(self.client.token_url)
    }

    /// `None` where the Provider cannot revoke a token, whatever a test sets.
    pub fn revoke_url(&self) -> Option<&str> {
        let url = self.overrides.revoke_url.as_deref();
        self.client.revoke_url.map(|own| url.unwrap_or(own))
    }

    pub fn redirect_timeout(&self) -> Duration {
        let seconds = self.overrides.redirect_timeout;
        seconds.map_or(REDIRECT_TIMEOUT, Duration::from_secs)
    }
}
