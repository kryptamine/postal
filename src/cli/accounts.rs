use std::error::Error;

use crate::{account::config::Config, account::xdg, domain::address::Address};

/// Every Account's address, in the order `config.toml` lists them.
pub fn emails() -> Result<Vec<Address>, Box<dyn Error>> {
    let configs = Config::load(&xdg::config_dir()?.join("config.toml"))?;
    Ok(configs.into_iter().map(|c| c.email).collect())
}

/// The Account `account` names, else every one.
pub fn named(account: Option<&str>) -> Result<Vec<Address>, Box<dyn Error>> {
    let emails = emails()?;
    let Some(account) = account else {
        return Ok(emails);
    };

    let named = emails.into_iter().find(|email| email.is(account));
    Ok(vec![named.ok_or_else(|| {
        format!("no Account {account} is set up")
    })?])
}
