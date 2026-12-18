use lettre::message::Mailbox;

use crate::{
    account::config::{ComposeFormat, Config},
    compose::editor::DraftEnv,
    compose::outgoing::Outgoing,
    domain::address::Address,
    domain::per_account::{AccountId, PerAccount},
};

#[derive(Clone, Copy)]
pub struct Accounts<'a>(pub &'a PerAccount<Config>);

impl<'a> Accounts<'a> {
    pub fn email(self, account: AccountId) -> &'a Address {
        &self.0[account].email
    }

    /// The address a Draft's notes keep: none with one Account, which
    /// every Draft goes out from.
    pub fn noted(self, account: AccountId) -> Option<&'a str> {
        self.several().then(|| self.email(account).as_str())
    }

    pub const fn several(self) -> bool {
        self.0.len() > 1
    }

    /// The Account whose address `email` is, as some mail spells it.
    pub fn of(self, email: &str) -> Option<AccountId> {
        self.0.position(|config| config.email.is(email))
    }

    /// The Account a Draft's notes name; the first for none or one no
    /// longer in the config.
    pub fn place(self, email: Option<&str>) -> Option<AccountId> {
        email
            .and_then(|email| self.of(email))
            .or_else(|| self.0.first())
    }

    /// The Account a Draft goes out from: the one its `From:` names, else
    /// the one its notes name. The error says why it has none.
    pub fn sender(self, from: Option<&Mailbox>, noted: Option<&str>) -> Result<AccountId, String> {
        let Some(from) = from else {
            return self
                .place(noted)
                .ok_or_else(|| "no Account to send from".to_owned());
        };

        let email = from.email.as_ref();
        self.of(email)
            .ok_or_else(|| format!("`From` is not an Account: {email}"))
    }

    /// What the editor on a Draft whose notes name `email` is told: the
    /// format it goes out in, as Send places it, and every Account's `From`.
    pub fn editor_env(self, email: Option<&str>) -> DraftEnv {
        let format = self
            .place(email)
            .map_or_else(ComposeFormat::default, |account| {
                self.0[account].compose_format
            });
        let senders = self
            .0
            .iter()
            .map(|(account, _)| self.outgoing(account).from().to_string());
        DraftEnv {
            format,
            senders: senders.collect(),
        }
    }

    pub fn outgoing(self, account: AccountId) -> Outgoing<'a> {
        Outgoing {
            config: &self.0[account],
        }
    }
}
