//! Postal's Releases: the latest GitHub publishes, and installing one over
//! the running binary. See docs/adr/0043-a-release-installs-itself-and-restarts-the-tui-when-idle.md.

pub mod install;
mod published;
pub mod version;

pub use published::latest;
