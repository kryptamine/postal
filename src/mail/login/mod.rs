mod consent;
mod granted;
mod password;

use std::{io, time::Duration};

pub use self::{
    consent::Consent,
    granted::Granted,
    password::{Servers, check_password},
};
use crate::{
    account::config::Config,
    account::method::Method,
    account::partial_config::PartialConfig,
    account::provider::Provider,
    account::sign_in::SignIn,
    domain::address::Address,
    domain::folder_name::FolderName,
    mail::imap::{self, ImapSession, Mode},
};

/// For connect, sign-in and `EXAMINE` together.
const VERIFY_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("login cancelled")]
    Cancelled,
    #[error("the IMAP server did not answer within {}s", VERIFY_TIMEOUT.as_secs())]
    Timeout,
    #[error(transparent)]
    Imap(#[from] imap::Error),
    /// The consent page sent back this `error` code.
    #[error("{} refused the sign-in: {code}", .provider.service())]
    Denied { provider: Provider, code: String },
    /// The browser did not come back in time.
    #[error("the browser did not come back within {}s", .0.as_secs())]
    NoRedirect(Duration),
    #[error("the sign-in listener on 127.0.0.1 failed: {0}")]
    Loopback(io::Error),
    /// The user unticked the mail permission on the consent screen.
    #[error("{} did not grant access to mail; leave the mail permission ticked", .0.service())]
    NoMailScope(Provider),
    /// Outlook accepted the sign-in but keeps IMAP closed for the mailbox.
    #[error(
        "Microsoft accepted the sign-in but keeps IMAP closed for this mailbox: \
         turn on IMAP in Outlook (Settings, Mail, Forwarding and IMAP); \
         a new account may take a day or more before IMAP opens"
    )]
    ImapClosed,
    /// The IMAP server refused the address or the password.
    #[error("{}", refused(*.0))]
    PasswordRefused(Provider),
}

fn refused(provider: Provider) -> String {
    match provider.method() {
        Method::Servers => "the mail server refused the address or the password".to_owned(),
        Method::AppPassword | Method::OAuth(_) => format!(
            "{} refused the address or the app-specific password",
            provider.service()
        ),
    }
}

/// What a login writes besides the secret.
enum Writes {
    /// The config names this Account already.
    SecretOnly,
    /// The Account is added to the config.
    Added,
    /// The config names this address at this other Provider, whose Cache
    /// goes with it.
    Moved(Provider),
}

/// The same address at another Provider is another Account, with another Cache.
fn writes(partial: &PartialConfig, email: &Address, provider: Provider) -> Writes {
    match partial.provider_of(email) {
        Some(written) if written == provider => Writes::SecretOnly,
        Some(written) => Writes::Moved(written),
        None => Writes::Added,
    }
}

async fn verify(config: &Config, sign_in: &SignIn) -> Result<(), Error> {
    let verified = async {
        let mut session = ImapSession::connect(config, sign_in).await?;
        session.open(FolderName::inbox(), Mode::Examine).await?;
        Ok::<(), Error>(())
    };

    match tokio::time::timeout(VERIFY_TIMEOUT, verified).await {
        Err(_elapsed) => Err(Error::Timeout),
        Ok(Err(Error::Imap(error))) if error.unconnected() => Err(Error::ImapClosed),
        Ok(verified) => verified,
    }
}
