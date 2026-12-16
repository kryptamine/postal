use std::{path::PathBuf, rc::Rc, time::Duration};

use futures::lock::Mutex;
use tokio::time::Instant;

use super::{
    Endpoints, Error, revocation,
    token_endpoint::{self, AccessToken},
};
use crate::account::{config::SecretStore, credential::Credential};

/// An access token this close to its expiry is refreshed before use, so a
/// connection never starts with one about to lapse.
const MARGIN: Duration = Duration::from_secs(60);

/// The refresh token and the access token it last bought, kept in memory only.
pub struct Tokens {
    endpoints: Endpoints,
    /// `None` while the login that granted the tokens has not saved them.
    keep: Option<Keep>,
    /// Locked through a refresh, so connections opening together buy one
    /// access token between them.
    held: Mutex<Held>,
}

/// Where a rotated refresh token is written, for the next start to read.
pub struct Keep {
    pub store: SecretStore,
    pub dir: PathBuf,
    pub key: String,
}

struct Held {
    refresh: Credential,
    /// `None` until a refresh succeeds.
    access: Option<Access>,
}

struct Access {
    token: Rc<Credential>,
    expires: Instant,
}

impl Tokens {
    pub fn new(refresh: Credential, endpoints: Endpoints, access: AccessToken) -> Self {
        Self {
            endpoints,
            keep: None,
            held: Mutex::new(Held {
                refresh,
                access: Some(Access::from(access)),
            }),
        }
    }

    /// The refresh token the secret store kept: the first connection buys
    /// the access token, so starting waits on no network.
    pub const fn stored(refresh: Credential, endpoints: Endpoints, keep: Keep) -> Self {
        Self {
            endpoints,
            keep: Some(keep),
            held: Mutex::new(Held {
                refresh,
                access: None,
            }),
        }
    }

    pub fn into_refresh(self) -> Credential {
        self.held.into_inner().refresh
    }

    /// Has the Provider revoke the refresh token, so a copy left anywhere
    /// signs in no more.
    pub async fn revoke(self) -> Result<(), revocation::Error> {
        let endpoints = self.endpoints.clone();
        let refresh = self.into_refresh();
        tokio::task::spawn_blocking(move || revocation::revoke(&endpoints, &refresh))
            .await
            .unwrap_or_else(|e| std::panic::resume_unwind(e.into_panic()))
    }

    /// The access token, refreshed first once it nears its expiry.
    #[expect(
        clippy::significant_drop_tightening,
        reason = "the lock is held through the refresh, so a second connection waits for its token"
    )]
    pub async fn access(&self) -> Result<Rc<Credential>, Error> {
        let mut held = self.held.lock().await;
        if let Some(access) = held.access.as_ref()
            && Instant::now() + MARGIN < access.expires
        {
            return Ok(Rc::clone(&access.token));
        }

        tracing::info!("refreshing the OAuth access token");
        let endpoints = self.endpoints.clone();
        let refresh = Credential::new(held.refresh.expose().to_owned());
        let fresh =
            tokio::task::spawn_blocking(move || token_endpoint::refresh(&endpoints, &refresh))
                .await
                .unwrap_or_else(|e| std::panic::resume_unwind(e.into_panic()))?;
        if let Some(rotated) = fresh.refresh {
            self.keep(&rotated);
            held.refresh = rotated;
        }

        let access = Access::from(fresh.access);
        let token = Rc::clone(&access.token);
        held.access = Some(access);
        Ok(token)
    }

    /// A failed write is only logged: the token in memory still works, and
    /// the next refresh writes again.
    fn keep(&self, rotated: &Credential) {
        if let Some(keep) = &self.keep
            && let Err(error) = keep.store.write(&keep.dir, &keep.key, rotated)
        {
            tracing::warn!("cannot keep the rotated refresh token: {error}");
        }
    }
}

impl From<AccessToken> for Access {
    fn from(access: AccessToken) -> Self {
        Self {
            token: Rc::new(access.token),
            expires: Instant::now() + access.expires_in,
        }
    }
}
