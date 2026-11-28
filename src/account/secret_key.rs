use crate::domain::address::Address;

/// What the secret store keeps a secret under, and what it was kept under
/// while the address as `config.toml` spells it made the key.
pub struct SecretKey {
    pub now: String,
    pub before: String,
}

/// The keys of an Account's own secret and of the SMTP password a server
/// may want apart from it, in that order.
pub fn keys(email: &Address, spelled: &str) -> [SecretKey; 2] {
    let smtp = |email: &str| format!("smtp:{email}");
    [
        SecretKey {
            now: email.to_string(),
            before: spelled.to_owned(),
        },
        SecretKey {
            now: smtp(email.as_str()),
            before: smtp(spelled),
        },
    ]
}
