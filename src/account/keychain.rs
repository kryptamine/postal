use std::path::{Path, PathBuf};

#[cfg(target_os = "macos")]
use apple_native_keyring_store::keychain::Store;
use keyring_core::Entry;
use keyring_core::api::CredentialStoreApi as _;
#[cfg(not(target_os = "macos"))]
use zbus_secret_service_keyring_store::Store;

use crate::account::credential::Credential;

const SERVICE: &str = "postal";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "keychain unavailable or locked: {source}\n\
         To keep the secret in a file instead, set `store = \"file\"` \
         under `[secrets]` in {}",
        .config.display()
    )]
    Unavailable {
        source: keyring_core::Error,
        config: PathBuf,
    },
}

/// Reads the credential of `account` from the OS keychain, `None` without an
/// entry. It never falls back to the file store; `config` is named in the
/// hint to switch to it.
pub fn read(account: &str, config: &Path) -> Result<Option<Credential>, Error> {
    let secret = forced_failure().map_or_else(|| entry(account)?.get_password(), Err);
    match secret {
        Ok(secret) => Ok(Some(Credential::new(secret))),
        Err(keyring_core::Error::NoEntry) => Ok(None),
        Err(source) => Err(Error::Unavailable {
            source,
            config: config.to_owned(),
        }),
    }
}

pub fn write(account: &str, secret: &Credential, config: &Path) -> Result<(), Error> {
    forced_failure()
        .map_or_else(|| entry(account)?.set_password(secret.expose()), Err)
        .map_err(|source| Error::Unavailable {
            source,
            config: config.to_owned(),
        })
}

/// Removes the credential of `account`; there being none is no error.
pub fn delete(account: &str, config: &Path) -> Result<(), Error> {
    let deleted = forced_failure().map_or_else(|| entry(account)?.delete_credential(), Err);
    match deleted {
        Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
        Err(source) => Err(Error::Unavailable {
            source,
            config: config.to_owned(),
        }),
    }
}

fn entry(account: &str) -> Result<Entry, keyring_core::Error> {
    Store::new()?.build(SERVICE, account, None)
}

/// Test seam: a test cannot lock the real keychain, so `POSTAL_KEYCHAIN_FAIL`
/// makes it refuse access, with the variable's value as the reason.
fn forced_failure() -> Option<keyring_core::Error> {
    let reason = std::env::var("POSTAL_KEYCHAIN_FAIL").ok()?;
    Some(keyring_core::Error::NoStorageAccess(reason.into()))
}
