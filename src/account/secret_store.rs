use std::{error::Error, path::Path};

use crate::{
    account::credential::Credential, account::keychain, account::secret,
    account::secret_key::SecretKey, account::written::written,
};

written! {
    /// Where every Account's secret is kept; `dir` is the config directory.
    #[derive(Default, Clone, Copy, PartialEq, Eq)]
    pub enum SecretStore {
        #[default]
        Keychain = "keychain",
        File = "file",
    }
}

impl SecretStore {
    /// The secret of `email`; `None` without one.
    pub fn read(self, dir: &Path, email: &str) -> Result<Option<Credential>, Box<dyn Error>> {
        Ok(match self {
            Self::Keychain => keychain::read(email, &dir.join("config.toml"))?,
            Self::File => secret::read(&secret::path(dir, email))?,
        })
    }

    /// The secret under `key`, moved there from where it was kept before.
    pub fn read_moving(
        self,
        dir: &Path,
        key: &SecretKey,
    ) -> Result<Option<Credential>, Box<dyn Error>> {
        let SecretKey { now, before } = key;
        if let Some(secret) = self.read(dir, now)? {
            return Ok(Some(secret));
        }

        if before == now {
            return Ok(None);
        }

        let Some(secret) = self.read(dir, before)? else {
            return Ok(None);
        };

        self.write(dir, now, &secret)?;
        self.delete(dir, before)?;
        tracing::info!("moved the secret of {before} to {now}");
        Ok(Some(secret))
    }

    /// Deletes the secret under `key` and under where it was kept before.
    pub fn forget(self, dir: &Path, key: &SecretKey) -> Result<(), Box<dyn Error>> {
        self.delete(dir, &key.now)?;
        self.delete(dir, &key.before)
    }

    /// Replaces any secret of `email`.
    pub fn write(self, dir: &Path, email: &str, secret: &Credential) -> Result<(), Box<dyn Error>> {
        match self {
            Self::Keychain => keychain::write(email, secret, &dir.join("config.toml"))?,
            Self::File => secret::write(&secret::path(dir, email), secret)?,
        }

        Ok(())
    }

    pub fn delete(self, dir: &Path, email: &str) -> Result<(), Box<dyn Error>> {
        match self {
            Self::Keychain => keychain::delete(email, &dir.join("config.toml"))?,
            Self::File => secret::delete(&secret::path(dir, email))?,
        }

        Ok(())
    }
}
