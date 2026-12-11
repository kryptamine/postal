use std::path::PathBuf;

use crate::domain::address::Address;
use crate::domain::per_account::AccountId;

pub enum Exit {
    Quit,
    /// `L` asked for the login flow of this Account, run with the terminal
    /// handed back. Left unfinished, a `refused` Account stays signed out;
    /// any other keeps its credentials.
    SignIn {
        account: AccountId,
        refused: bool,
    },
    /// Settings asked for the Onboarding from the Provider list.
    AddAccount,
    /// Settings asked to unlink the Account of this address.
    Unlink(Address),
    /// Settings changed what the Accounts read at start.
    Reload,
    /// A TUI in another terminal took the session over.
    Moved,
    /// A Release was installed at this path: the TUI runs it in its place.
    Restart(PathBuf),
}
