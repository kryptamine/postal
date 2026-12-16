use std::{error::Error, path::Path};

use crate::{
    account::config::Config,
    account::credential::Credential,
    account::oauth::{Keep, Tokens},
    account::secret_key,
};

/// How the Account signs in to its servers, as its Provider decides.
pub enum SignIn {
    OAuth(Box<Tokens>),
    /// A password, for a Provider with no OAuth (ADR 0003); SMTP takes
    /// `smtp` when the server wants one of its own.
    Password {
        password: Credential,
        smtp: Option<Credential>,
    },
}

impl SignIn {
    /// How `config` signs in, from its secret; `None` once that is lost.
    pub fn stored(config: &Config, dir: &Path) -> Result<Option<Self>, Box<dyn Error>> {
        let store = config.secrets;
        let [own, smtp] = secret_key::keys(&config.email, &config.spelled);
        let Some(secret) = store.read_moving(dir, &own)? else {
            return Ok(None);
        };

        Ok(Some(match &config.oauth {
            Some(endpoints) => {
                let keep = Keep {
                    store,
                    dir: dir.to_owned(),
                    key: own.now,
                };

                Self::OAuth(Box::new(Tokens::stored(secret, endpoints.clone(), keep)))
            }
            None => Self::Password {
                password: secret,
                smtp: store.read_moving(dir, &smtp)?,
            },
        }))
    }

    /// What the secret store keeps: the refresh token or the password, and
    /// the SMTP password kept apart from it, if any.
    pub fn into_secrets(self) -> (Credential, Option<Credential>) {
        match self {
            Self::OAuth(tokens) => (tokens.into_refresh(), None),
            Self::Password { password, smtp } => (password, smtp),
        }
    }
}
