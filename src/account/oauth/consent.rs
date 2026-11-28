use super::{Endpoints, percent::encode, pkce::Pkce};

/// The page where the user grants Postal the mail scope, with the email
/// `hint` filled in.
pub fn url(
    endpoints: &Endpoints,
    redirect_uri: &str,
    pkce: &Pkce,
    state: &str,
    hint: Option<&str>,
) -> String {
    let client = endpoints.client;
    let mut params = vec![
        ("client_id", client.id),
        ("redirect_uri", redirect_uri),
        ("response_type", "code"),
        ("scope", client.scope),
        ("code_challenge", &pkce.challenge),
        ("code_challenge_method", "S256"),
        ("state", state),
    ];
    params.extend(client.consent.iter().copied());
    params.extend(hint.map(|hint| ("login_hint", hint)));
    let query: Vec<String> = params
        .iter()
        .map(|(name, value)| format!("{name}={}", encode(value)))
        .collect();
    format!("{}?{}", endpoints.authorization_url(), query.join("&"))
}
