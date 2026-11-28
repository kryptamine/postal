use crate::account::oauth::Client;

/// How an Account at a Provider signs in.
#[derive(Clone, Copy)]
pub enum Method {
    /// In the browser, through Postal's OAuth client there.
    OAuth(&'static Client),
    /// By an app-specific password, at the Provider's own servers.
    AppPassword,
    /// By a password, at the servers typed for the Account.
    Servers,
}
