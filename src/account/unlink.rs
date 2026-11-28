use std::{error::Error, path::Path};

use crate::{
    account::config_file::ConfigFile, account::partial_config::PartialConfig,
    account::sign_in::smtp_key, account::xdg, cache, domain::address::Address,
};

/// Takes the Account of `email` out of `config.toml` in `dir`, then deletes
/// its Cache rows and its secret: a config never names it without them.
/// The secret goes last, as a locked keychain refuses it most often.
pub fn unlink(dir: &Path, email: &Address) -> Result<(), Box<dyn Error>> {
    let path = dir.join("config.toml");
    let config = PartialConfig::load(&path)?;
    let named = config
        .configs()
        .into_iter()
        .find(|named| named.email == *email);
    let mut file = ConfigFile::load(&path)?;
    file.remove_account(email);
    file.save()?;
    cache::forget(&xdg::cache_dir()?, email)?;
    // A secret not yet read since addresses were lowercased is under its spelling.
    let spelled = named.map_or_else(|| email.to_string(), |named| named.spelled);
    let mut keys = vec![smtp_key(email), email.to_string()];
    if spelled != **email {
        keys.extend([smtp_key(&spelled), spelled]);
    }

    for key in &keys {
        config.secrets.delete(dir, key)?;
    }
    tracing::info!("unlinked {email}");
    Ok(())
}
