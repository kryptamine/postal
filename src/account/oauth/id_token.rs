use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;

#[derive(Deserialize)]
struct Claims {
    email: Option<String>,
    /// Microsoft leaves `email` out for some work accounts; this is then
    /// the address they sign in with.
    preferred_username: Option<String>,
}

/// The Account's address from an `OpenID Connect` ID token. The signature goes
/// unchecked: the token came straight from the Provider's endpoint over TLS.
pub fn email(id_token: &str) -> Option<String> {
    let payload = id_token.split('.').nth(1)?;
    let json = URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?;
    let claims: Claims = serde_json::from_slice(&json).ok()?;
    claims.email.or(claims.preferred_username)
}
