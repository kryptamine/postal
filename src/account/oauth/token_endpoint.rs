use std::time::Duration;

use serde::Deserialize;

use super::{Endpoints, Error, error::Kind, id_token};
use crate::account::credential::Credential;

const TIMEOUT: Duration = Duration::from_secs(30);

pub struct AccessToken {
    pub token: Credential,
    pub expires_in: Duration,
}

impl AccessToken {
    const fn new(token: String, expires_in: u64) -> Self {
        Self {
            token: Credential::new(token),
            expires_in: Duration::from_secs(expires_in),
        }
    }
}

/// What the authorization code is traded for.
pub struct Grant {
    pub access: AccessToken,
    pub refresh: Credential,
    /// Space-separated, as granted rather than as asked.
    scope: String,
    pub email: String,
}

impl Grant {
    pub fn includes(&self, wanted: &str) -> bool {
        self.scope.split(' ').any(|scope| scope == wanted)
    }
}

/// What a refresh buys. Microsoft rotates the refresh token on every
/// refresh; Google keeps the old one and sends none.
pub struct Refreshed {
    pub access: AccessToken,
    pub refresh: Option<Credential>,
}

#[derive(Deserialize)]
struct Answer {
    access_token: String,
    expires_in: u64,
    refresh_token: Option<String>,
    #[serde(default)]
    scope: String,
    id_token: Option<String>,
}

#[derive(Deserialize)]
struct Refusal {
    error: String,
    error_description: Option<String>,
}

/// Blocks on the network.
pub fn exchange(
    endpoints: &Endpoints,
    code: &Credential,
    verifier: &str,
    redirect_uri: &str,
) -> Result<Grant, Error> {
    let answer = post(
        endpoints,
        &[
            ("grant_type", "authorization_code"),
            ("code", code.expose()),
            ("code_verifier", verifier),
            ("redirect_uri", redirect_uri),
        ],
    )?;
    let missing = |field| Error {
        provider: endpoints.client.provider,
        kind: Kind::Invalid(format!("no `{field}`")),
    };
    let refresh = answer
        .refresh_token
        .ok_or_else(|| missing("refresh_token"))?;
    let email = answer
        .id_token
        .as_deref()
        .and_then(id_token::email)
        .ok_or_else(|| missing("email in `id_token`"))?;
    Ok(Grant {
        access: AccessToken::new(answer.access_token, answer.expires_in),
        refresh: Credential::new(refresh),
        scope: answer.scope,
        email,
    })
}

/// Blocks on the network.
pub fn refresh(endpoints: &Endpoints, refresh: &Credential) -> Result<Refreshed, Error> {
    let client = endpoints.client;
    let mut form = vec![
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh.expose()),
    ];
    form.extend(client.scope_on_refresh.then_some(("scope", client.scope)));
    let answer = post(endpoints, &form)?;
    Ok(Refreshed {
        access: AccessToken::new(answer.access_token, answer.expires_in),
        refresh: answer.refresh_token.map(Credential::new),
    })
}

/// Answers every status, for the caller to read the refusal.
pub(super) fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        .build()
        .into()
}

fn post(endpoints: &Endpoints, form: &[(&str, &str)]) -> Result<Answer, Error> {
    let client = endpoints.client;
    let error = |kind| Error {
        provider: endpoints.client.provider,
        kind,
    };
    let http = |e: ureq::Error| error(Kind::Http(e.to_string()));
    let secret = client.secret.map(|secret| ("client_secret", secret));
    let identity = std::iter::once(("client_id", client.id)).chain(secret);
    let mut response = agent(TIMEOUT)
        .post(&*endpoints.token_url())
        .send_form(identity.chain(form.iter().copied()))
        .map_err(http)?;
    let success = response.status().is_success();
    let body = response.body_mut().read_to_string().map_err(http)?;
    if success {
        return serde_json::from_str(&body).map_err(|e| error(Kind::Invalid(e.to_string())));
    }

    let refusal: Refusal = serde_json::from_str(&body)
        .map_err(|_unparsed| error(Kind::Invalid(format!("HTTP {}", response.status()))))?;
    Err(error(Kind::Refused {
        error: refusal.error,
        description: refusal.error_description,
    }))
}
