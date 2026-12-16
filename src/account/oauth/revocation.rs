use super::{Endpoints, Error, error::Kind, token_endpoint};
use crate::account::credential::Credential;

/// Asks the Provider to revoke `token` (RFC 7009), so a copy left anywhere
/// signs in no more; `Ok` at once where the Provider cannot. Blocks on the
/// network.
pub fn revoke(endpoints: &Endpoints, token: &Credential) -> Result<(), Error> {
    let Some(url) = endpoints.revoke_url() else {
        return Ok(());
    };

    let error = |kind| Error {
        provider: endpoints.client.provider,
        kind,
    };
    let response = token_endpoint::agent()
        .post(&*url)
        .send_form([("token", token.expose())])
        .map_err(|e| error(Kind::Http(e.to_string())))?;
    if response.status().is_success() {
        return Ok(());
    }

    Err(error(Kind::Invalid(format!(
        "HTTP {} from the revocation endpoint",
        response.status()
    ))))
}
