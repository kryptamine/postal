use std::{error::Error, path::Path};

use crate::{
    account::config_file::ConfigFile, account::partial_config::PartialConfig, account::secret_key,
    account::xdg, cache, domain::address::Address,
};

/// Takes the Account of `email` out of `config.toml` in `dir`, then deletes
/// its Cache rows and its secret: a config never names it without them.
/// The secret goes last, as a locked keychain refuses it most often.
pub fn unlink(dir: &Path, email: &Address) -> Result<(), Box<dyn Error>> {
    let path = dir.join("config.toml");
    let config = PartialConfig::load(&path)?;
    // Named no longer when an unlink failed at the secret and is tried again.
    let spelled = config
        .spelled_of(email)
        .unwrap_or(email.as_str())
        .to_owned();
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
