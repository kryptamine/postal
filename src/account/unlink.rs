use std::{error::Error, path::Path};

use crate::{
    account::config_file::ConfigFile, account::method::Method, account::oauth::revocation,
    account::partial_config::PartialConfig, account::provider::Provider, account::secret_key,
    account::secret_key::SecretKey, account::xdg, cache, domain::address::Address,
};

/// Revokes an OAuth token, offline in vain, then takes the Account of `email`
/// out of `config.toml` in `dir`, its Cache rows and its secret last: a locked
/// keychain refuses most often, and a config never names one without them.
pub fn unlink(dir: &Path, email: &Address) -> Result<(), Box<dyn Error>> {
    let path = dir.join("config.toml");
    let config = PartialConfig::load(&path)?;
    // Named no longer when an unlink failed at the secret and is tried again.
    let spelled = config
        .spelled_of(email)
        .unwrap_or(email.as_str())
        .to_owned();
    let keys = secret_key::keys(email, &spelled);
    revoke(dir, &config, email, &keys[0]);
    let mut file = ConfigFile::load(&path)?;
    file.remove_account(email);
    file.save()?;
    cache::forget(&xdg::cache_dir()?, email)?;
    for key in &keys {
        config.secrets.forget(dir, key)?;
    }

    tracing::info!("unlinked {email}");
    Ok(())
}

fn revoke(dir: &Path, config: &PartialConfig, email: &Address, key: &SecretKey) {
    let Some(Method::OAuth(client)) = config.provider_of(email).map(Provider::method) else {
        return;
    };

    let read = |name: &str| config.secrets.read(dir, name).ok().flatten();
    let Some(token) = read(&key.now).or_else(|| read(&key.before)) else {
        return;
    };

    match revocation::revoke(&config.oauth.endpoints(client), &token) {
        Ok(()) => tracing::info!("revoked the token of {email}"),
        Err(error) => tracing::warn!("revoking the token of {email} failed: {error}"),
    }
}
