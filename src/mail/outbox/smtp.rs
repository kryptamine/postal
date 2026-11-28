use std::time::Duration;

use lettre::{
    AsyncSmtpTransport, AsyncTransport, Tokio1Executor,
    address::Envelope,
    transport::smtp::{
        self,
        authentication::{Credentials, Mechanism},
        client::{Tls, TlsParameters},
    },
};

use crate::{account::config::Config, account::oauth, account::sign_in::SignIn};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The OAuth access token could not be refreshed.
    #[error(transparent)]
    Token(#[from] oauth::Error),
    /// The connection failed, or the server refused: its answer, as it said it.
    #[error("SMTP: {0}")]
    Smtp(#[from] smtp::Error),
    /// The Send outlasted its limit, the server gone silent.
    #[error("SMTP: no answer within {} s", .0.as_secs())]
    TimedOut(Duration),
}

impl Error {
    /// A `5xx` reply: sending the same Message again fails the same way.
    /// A `53x` refuses the sign-in, which is the Account's to fix.
    pub fn refused(&self) -> bool {
        let Self::Smtp(source) = self else {
            return false;
        };

        let sign_in = source
            .status()
            .is_some_and(|code| code.to_string().starts_with("53"));
        source.is_permanent() && !sign_in
    }
}

/// What a Send may take besides its bytes: connect, sign-in and replies.
const PATIENCE: Duration = Duration::from_secs(60);
/// The slowest upload a Send waits out: 25 MB in about six minutes.
const RATE: u64 = 64 * 1024;

/// How long a Send of `bytes` may take. lettre bounds only the connect, so
/// this is all that ends a server gone silent. Tests set
/// `POSTAL_SMTP_PATIENCE` in seconds, in place of `PATIENCE`.
fn limit(bytes: usize) -> Duration {
    let patience = std::env::var("POSTAL_SMTP_PATIENCE")
        .ok()
        .and_then(|secs| secs.parse().ok())
        .map_or(PATIENCE, Duration::from_secs);
    patience + Duration::from_secs(u64::try_from(bytes).unwrap_or(u64::MAX) / RATE)
}

/// Hands `message` to the `[smtp]` server for `envelope`, signed in as the
/// Account: by `XOAUTH2`, or by its password and username, which is the
/// full address unless the config names another.
pub async fn send(
    config: &Config,
    sign_in: &SignIn,
    envelope: &Envelope,
    message: &[u8],
) -> Result<(), Error> {
    let handed = async {
        let (secret, mechanisms) = match sign_in {
            SignIn::OAuth(tokens) => {
                let access = tokens.access().await?;
                (access.expose().to_owned(), vec![Mechanism::Xoauth2])
            }
            SignIn::Password { password, smtp } => (
                smtp.as_ref().unwrap_or(password).expose().to_owned(),
                vec![Mechanism::Plain, Mechanism::Login],
            ),
        };

        let server = &config.smtp;
        let username = server.username.as_ref().or(config.imap.username.as_ref());
        let username = username.map_or_else(|| config.email.to_string(), Clone::clone);
        // Plaintext is allowed only on loopback, by the config.
        let tls = if !server.tls {
            Tls::None
        } else if server.starttls {
            Tls::Required(TlsParameters::new(server.host.clone())?)
        } else {
            Tls::Wrapper(TlsParameters::new(server.host.clone())?)
        };

        AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&server.host)
            .port(server.port)
            .tls(tls)
            .credentials(Credentials::new(username, secret))
            .authentication(mechanisms)
            .build()
            .send_raw(envelope, message)
            .await?;
        Ok::<_, Error>(())
    };

    let limit = limit(message.len());
    tokio::time::timeout(limit, handed)
        .await
        .map_err(|_elapsed| Error::TimedOut(limit))?
}
