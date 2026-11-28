use std::{fmt, str::FromStr};

/// An Account's email address, checked as SMTP takes it and kept in one
/// spelling: trimmed and lowercased, so every key made from it agrees.
#[derive(Clone, PartialEq, Eq)]
pub struct Address(lettre::Address);

#[derive(Debug, thiserror::Error)]
#[error("not an email address: {0}")]
pub struct Invalid(String);

impl Address {
    pub fn as_str(&self) -> &str {
        self.0.as_ref()
    }

    pub fn domain(&self) -> &str {
        self.0.domain()
    }

    /// As SMTP and the headers take it.
    pub const fn smtp(&self) -> &lettre::Address {
        &self.0
    }

    /// Whether `other`, as some mail spells it, is this address.
    pub fn is(&self, other: &str) -> bool {
        other.trim().to_lowercase() == self.as_str()
    }
}

impl FromStr for Address {
    type Err = Invalid;

    fn from_str(written: &str) -> Result<Self, Invalid> {
        let normal = written.trim().to_lowercase();
        lettre::Address::from_str(&normal)
            .map(Self)
            .map_err(|_bad| Invalid(written.to_owned()))
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Debug for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
