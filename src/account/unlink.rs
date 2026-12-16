use std::{error::Error, path::Path};

use crate::{
    account::config_file::ConfigFile, account::partial_config::PartialConfig, account::secret_key,
    account::sign_in::SignIn, account::xdg, cache, domain::address::Address,
};

/// Revokes an OAuth token, offline in vain, then takes the Account of `email`
/// out of `config.toml` in `dir`, its Cache rows and its secret last: a locked
/// keychain refuses most often, and a config never names one without them.
pub async fn unlink(dir: &Path, email: &Address) -> Result<(), Box<dyn Error>> {
    let path = dir.join("config.toml");
    let config = PartialConfig::load(&path)?;
    // Named no longer when an unlink failed at the secret and is tried again.
    let spelled = config
        .spelled_of(email)
        .unwrap_or(email.as_str())
        .to_owned();
    revoke(dir, &config, email).await;
    let mut file = ConfigFile::load(&path)?;
    file.remove_account(email);
    file.save()?;
    cache::forget(&xdg::cache_dir()?, email)?;
    for key in secret_key::keys(email, &spelled) {
        config.secrets.forget(dir, &key)?;
    }

    tracing::info!("unlinked {email}");
    Ok(())
}

/// A secret that cannot be read here is left to the delete below to report.
async fn revoke(dir: &Path, config: &PartialConfig, email: &Address) {
    let Some(provider) = config.provider_of(email) else {
        return;
    };

    let account = config.account(email.clone(), provider);
    let Ok(Some(SignIn::OAuth(tokens))) = SignIn::stored(&account, dir) else {
        return;
    };

    match tokens.revoke().await {
        Ok(()) => tracing::info!("revoked the token of {email}"),
        Err(error) => tracing::warn!("revoking the token of {email} failed: {error}"),
    }
}
