//! Signing in through a Provider's OAuth: the consent in the browser with
//! PKCE, and the token endpoint. See docs/adr/0003-embedded-oauth-client.md.

pub mod client;
pub mod consent;
mod endpoints;
mod error;
mod id_token;
mod landing;
pub mod loopback;
mod percent;
pub mod pkce;
pub mod revocation;
pub mod token_endpoint;
mod tokens;

pub use client::Client;
pub use endpoints::{Endpoints, Overrides};
pub use error::Error;
pub use tokens::{Keep, Tokens};
