use std::{cell::RefCell, collections::HashMap};

use super::Cache;
use crate::domain::{folder_name::FolderName, per_account::AccountId};

/// The Folders whose first fetch is writing its pages, of every Account,
/// in memory alone. Counted: both connections may fetch one Folder at once.
#[derive(Default)]
pub(super) struct FirstFetches(RefCell<HashMap<(AccountId, FolderName), usize>>);

/// Marks a Folder whose first fetch is writing its pages until dropped: the
/// rows below the written ones are on their way.
pub struct FirstFetch<'a> {
    fetches: &'a FirstFetches,
    key: (AccountId, FolderName),
}

impl Cache {
    pub fn first_fetch(&self, folder: &FolderName) -> FirstFetch<'_> {
        let fetches = self.first_fetches();
        let key = (self.account(), folder.clone());
        *fetches.0.borrow_mut().entry(key.clone()).or_default() += 1;
        FirstFetch { fetches, key }
    }

    pub fn in_first_fetch(&self, folder: &FolderName) -> bool {
        let key = (self.account(), folder.clone());
        self.first_fetches().0.borrow().contains_key(&key)
    }
}

impl Drop for FirstFetch<'_> {
    fn drop(&mut self) {
        let mut counts = self.fetches.0.borrow_mut();
        if let Some(count) = counts.get_mut(&self.key) {
            *count -= 1;
            if *count == 0 {
                counts.remove(&self.key);
            }
        }
    }
}
