use std::cell::RefCell;

use super::Cache;
use crate::domain::{folder_name::FolderName, per_account::AccountId};

/// The Folders cached anew under another UIDVALIDITY, by either connection
/// of every Account, that nobody took yet; in memory alone.
#[derive(Default)]
pub(super) struct Refetched(RefCell<Vec<(AccountId, FolderName)>>);

impl Cache {
    /// The Account's since the last call: what was known by their old UIDs
    /// is to be forgotten.
    pub fn take_refetched(&self) -> Vec<FolderName> {
        let mut refetched = self.refetched().0.borrow_mut();
        let ours = refetched.extract_if(.., |(account, _)| *account == self.account());
        ours.map(|(_, folder)| folder).collect()
    }

    pub(super) fn note_refetched(&self, folder: &FolderName) {
        let noted = (self.account(), folder.clone());
        let mut refetched = self.refetched().0.borrow_mut();
        if !refetched.contains(&noted) {
            refetched.push(noted);
        }
    }
}
