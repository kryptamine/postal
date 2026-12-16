use std::time::Duration;

use super::{Endpoints, token_endpoint};
use crate::account::credential::Credential;

/// An unlink waits on it, and the local copy of the token goes either way.
const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot reach the revocation endpoint: {0}")]
    Unreachable(String),
    #[error("the revocation endpoint answered HTTP {0}")]
    Refused(u16),
}

/// Asks the Provider to revoke `token` (RFC 7009); `Ok` at once where the
/// Provider cannot. Blocks on the network.
pub fn revoke(endpoints: &Endpoints, token: &Credential) -> Result<(), Error> {
    let Some(url) = endpoints.revoke_url() else {
        return Ok(());
    };

    let response = token_endpoint::agent(TIMEOUT)
        .post(&*url)
        .send_form([("token", token.expose())])
        .map_err(|e| Error::Unreachable(e.to_string()))?;
    let status = response.status();
    if status.is_success() {
        Ok(())
    } else {
        Err(Error::Refused(status.as_u16()))
    }
}
