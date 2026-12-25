use std::error::Error;

use crate::{account::config::Config, account::xdg, domain::address::Address};

/// Every Account's address, in the order `config.toml` lists them.
pub fn emails() -> Result<Vec<Address>, Box<dyn Error>> {
    Ok(configs()?.into_iter().map(|c| c.email).collect())
}

fn configs() -> Result<Vec<Config>, Box<dyn Error>> {
    Ok(Config::load(&xdg::config_dir()?.join("config.toml"))?)
}

pub fn named(account: Option<&str>) -> Result<Vec<Address>, Box<dyn Error>> {
    account.map_or_else(emails, |account| Ok(vec![config(account)?.email]))
}

pub fn config(account: &str) -> Result<Config, Box<dyn Error>> {
    let named = configs()?.into_iter().find(|c| c.email.is(account));
    Ok(named.ok_or_else(|| format!("no Account {account} is set up"))?)
}

pub fn signed_out(account: &str) -> String {
    format!("{account}: signed out; open Postal to sign in")
}
