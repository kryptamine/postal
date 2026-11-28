use std::{fmt, ops::Deref, str::FromStr};

/// An Account's email address, checked as SMTP takes it and kept in one
/// spelling: trimmed and lowercased, so every key made from it agrees.
#[derive(Clone, PartialEq, Eq)]
pub struct Address(String);

#[derive(Debug, thiserror::Error)]
#[error("not an email address: {0}")]
pub struct Invalid(String);

impl Address {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether `other`, as some mail spells it, is this address.
    pub fn is(&self, other: &str) -> bool {
        other.trim().to_lowercase() == self.0
    }

    pub fn domain(&self) -> &str {
        self.0.rsplit_once('@').map_or("", |(_, domain)| domain)
    }
}

impl FromStr for Address {
    type Err = Invalid;

    fn from_str(written: &str) -> Result<Self, Invalid> {
        let normal = written.trim().to_lowercase();
        lettre::Address::from_str(&normal)
            .map(|_checked| Self(normal))
            .map_err(|_bad| Invalid(written.to_owned()))
    }
}

impl Deref for Address {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl fmt::Debug for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
