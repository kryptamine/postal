use std::path::Path;

use super::{Error, Granted, verify};
use crate::{
    account::browser,
    account::credential::Credential,
    account::oauth::{
        Client, Endpoints, Tokens, consent,
        loopback::{Loopback, Outcome},
        pkce::{self, Pkce},
        token_endpoint,
    },
    account::partial_config::PartialConfig,
    account::sign_in::SignIn,
    domain::address::Address,
};

/// A Provider's consent page, opened in the browser: the Account is whoever
/// signs in there. Nothing is written before the IMAP server accepts it.
pub struct Consent {
    partial: PartialConfig,
    endpoints: Endpoints,
    loopback: Loopback,
    pkce: Pkce,
    state: String,
    /// For the user to open when the browser did not.
    pub url: String,
}

impl Consent {
    /// Opens the page of `client`, which offers the Account `hint` first.
    pub async fn open(
        dir: &Path,
        client: &'static Client,
        hint: Option<&str>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let partial = PartialConfig::load(&dir.join("config.toml"))?;
        let endpoints = partial.oauth.endpoints(client);

        let pkce = Pkce::new()?;
        let state = pkce::random()?;
        let loopback = Loopback::bind().await.map_err(Error::Loopback)?;
        let url = consent::url(&endpoints, &loopback.redirect_uri, &pkce, &state, hint);
        // The URL is printed whatever the opener does.
        if let Err(error) = browser::open(&url, drop) {
            tracing::warn!("cannot open the browser: {error}");
        }

        Ok(Self {
            partial,
            endpoints,
            loopback,
            pkce,
            state,
            url,
        })
    }

    /// The code the browser came back with.
    pub async fn code(&self) -> Result<Credential, Error> {
        let waited = self.endpoints.redirect_timeout();
        let outcome = tokio::time::timeout(waited, self.loopback.outcome(&self.state))
            .await
            .map_err(|_elapsed| Error::NoRedirect(waited))?
            .map_err(Error::Loopback)?;
        match outcome {
            Outcome::Code(code) => Ok(code),
            Outcome::Refused(code) => Err(Error::Denied {
                provider: self.endpoints.client.provider,
                code,
            }),
        }
    }

    /// Trades `code` for tokens and signs in to the IMAP server with them.
    pub async fn grant(self, code: &Credential) -> Result<Granted, Box<dyn std::error::Error>> {
        let client = self.endpoints.client;
        let grant = token_endpoint::exchange(
            &self.endpoints,
            code,
            &self.pkce.verifier,
            &self.loopback.redirect_uri,
        )?;
        if !grant.includes(client.mail_scope) {
            return Err(Error::NoMailScope(client.provider).into());
        }

        let email: Address = grant.email.parse()?;
        let config = self.partial.account(email, client.provider);
        let sign_in = SignIn::OAuth(Box::new(Tokens::new(
            grant.refresh,
            self.endpoints,
            grant.access,
        )));
        verify(&config, &sign_in).await?;
        Ok(Granted::of(&self.partial, config, sign_in))
    }
}
