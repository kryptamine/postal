#[cfg(target_os = "macos")]
mod address_book;
pub mod atomic_file;
pub mod autoconfig;
pub mod browser;
pub mod config;
pub mod config_file;
pub mod contacts;
#[cfg(target_os = "macos")]
mod contacts_fake;
#[cfg(target_os = "macos")]
pub mod contacts_process;
pub mod credential;
#[cfg_attr(
    not(target_os = "macos"),
    expect(dead_code, reason = "compiled everywhere, so every system lints it")
)]
mod handler_app;
#[cfg_attr(
    target_os = "macos",
    expect(dead_code, reason = "compiled everywhere, so every system lints it")
)]
mod handler_desktop;
pub mod keychain;
pub mod mailto_handler;
pub mod method;
pub mod named_file;
pub mod oauth;
pub mod partial_config;
pub mod postal_app;
pub mod private_dirs;
pub mod provider;
pub mod release;
mod removed;
pub mod run;
mod secret;
pub mod secret_key;
mod secret_store;
pub mod sign_in;
pub mod signature;
pub mod unlink;
mod user_dirs;
mod written;
pub mod xdg;
