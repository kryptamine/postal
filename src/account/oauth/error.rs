use std::fmt;

use crate::account::provider::Provider;

/// A token request that failed at `provider`.
#[derive(Debug)]
pub struct Error {
    pub(super) provider: Provider,
    pub(super) kind: Kind,
}

#[derive(Debug)]
pub enum Kind {
    /// The token endpoint could not be reached or broke off.
    Http(String),
    /// The token endpoint answered with an OAuth error code.
    Refused {
        error: String,
        description: Option<String>,
    },
    /// An answer Postal cannot read.
    Invalid(String),
}

impl Error {
    /// The refresh token was revoked or expired: only a new login helps.
    pub fn signed_out(&self) -> bool {
        matches!(&self.kind, Kind::Refused { error, .. } if error == "invalid_grant")
    }

    /// The network failed, not the Provider.
    pub const fn unreachable(&self) -> bool {
        matches!(self.kind, Kind::Http(_))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let service = self.provider.service();
        match &self.kind {
            Kind::Http(reason) => write!(f, "cannot reach {service}'s token endpoint: {reason}"),
            Kind::Refused { .. } if self.signed_out() => write!(
                f,
                "{service} no longer accepts this sign-in (invalid_grant); sign in again with `postal login`"
            ),
            Kind::Refused {
                error,
                description: Some(description),
            } => write!(
                f,
                "{service} refused the token request: {error}: {description}"
            ),
            Kind::Refused { error, .. } => {
                write!(f, "{service} refused the token request: {error}")
            }
            Kind::Invalid(reason) => {
                write!(
                    f,
                    "unreadable answer from {service}'s token endpoint: {reason}"
                )
            }
        }
    }
}

impl std::error::Error for Error {}
