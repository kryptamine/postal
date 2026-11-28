use std::path::Path;

use super::{Writes, writes};
use crate::{
    account::config::{Config, SecretStore},
    account::config_file::ConfigFile,
    account::credential::Credential,
    account::method::Method,
    account::partial_config::PartialConfig,
    account::provider::Provider,
    account::secret_key,
    account::sign_in::SignIn,
    account::xdg,
    cache,
    domain::address::Address,
};

/// A sign-in the IMAP server accepted, not yet written.
pub struct Granted {
    config: Config,
    secret: Credential,
    smtp_secret: Option<Credential>,
    writes: Writes,
    /// The config names no other Account, whose secret a new store would strand.
    alone: bool,
    /// The store differs from the one the config names.
    switched: bool,
}

impl Granted {
    /// What saving `config` writes, judged against the config on disk, `partial`.
    pub(super) fn of(partial: &PartialConfig, config: Config, sign_in: SignIn) -> Self {
        let writes = writes(partial, &config.email, config.provider);
        let alone = partial.accounts().all(|(email, _)| *email == config.email);
        let (secret, smtp_secret) = sign_in.into_secrets();
        Self {
            config,
            secret,
            smtp_secret,
            writes,
            alone,
            switched: false,
        }
    }

    /// The other Provider the config names this address at, which saving
    /// replaces.
    pub const fn replaces(&self) -> Option<Provider> {
        match self.writes {
            Writes::Moved(provider) => Some(provider),
            Writes::SecretOnly | Writes::Added => None,
        }
    }

    pub const fn email(&self) -> &Address {
        &self.config.email
    }

    pub const fn provider(&self) -> Provider {
        self.config.provider
    }

    /// Whether the secret may go to the file store instead: only while no
    /// other Account keeps one where it is.
    pub const fn may_keep_in_file(&self) -> bool {
        self.alone && matches!(self.config.secrets, SecretStore::Keychain)
    }

    /// Saves to the file store from now on, and names it in the config,
    /// which moves every Account there: hence alone, else nothing changes.
    pub const fn keep_in_file(&mut self) {
        if self.may_keep_in_file() {
            self.config.secrets = SecretStore::File;
            self.switched = true;
        }
    }

    /// Writes the secret, then the config when it changed; a failure
    /// leaves the secret here, to save again.
    pub fn save(&self, dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let config_path = dir.join("config.toml");
        let config = &self.config;
        // The secret goes first, so a config never names an Account without one.
        let secrets = config.secrets;
        let [own, smtp] = secret_key::keys(&config.email, &config.spelled);
        secrets.write(dir, &own.now, &self.secret)?;
        // A blank SMTP password keeps the one stored, while SMTP has a username.
        match &self.smtp_secret {
            Some(secret) => secrets.write(dir, &smtp.now, secret)?,
            None if config.smtp.username.is_none() => secrets.delete(dir, &smtp.now)?,
            None => {}
        }

        // Before the config, so the Account never opens the old Provider's Cache.
        if matches!(self.writes, Writes::Moved(_)) {
            cache::delete(&xdg::cache_dir()?)?;
        }

        // The servers of a generic Provider may have been typed anew.
        let own_servers = matches!(config.provider.method(), Method::Servers);
        if own_servers || self.switched || !matches!(self.writes, Writes::SecretOnly) {
            let mut file = ConfigFile::load(&config_path)?;
            file.set_account(&config.email, config.provider);
            if own_servers {
                file.set_servers(&config.email, &config.imap, &config.smtp);
            }

            if self.switched {
                file.set_secrets(config.secrets);
            }

            file.save()?;
        }

        Ok(())
    }
}
