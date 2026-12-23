use std::fmt;

use crate::domain::{folder_name::FolderName, stable_hash::stable_hash, uid::Uid};

/// The key a Message's body is cached under: Gmail's `X-GM-MSGID`, which
/// survives a UIDVALIDITY change, else its Folder, UIDVALIDITY and UID hashed.
/// See docs/adr/0005-body-cache-key.md.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct BodyKey(i64);

impl BodyKey {
    pub const fn of_gmail(msgid: u64) -> Self {
        Self(msgid.cast_signed())
    }

    pub fn of_uid(folder: &FolderName, uid_validity: u32, uid: Uid) -> Self {
        // No name holds a NUL, so none runs into the numbers after it.
        let name = folder.as_str().bytes().chain([0]);
        let numbers = uid_validity.to_be_bytes().into_iter();
        let numbers = numbers.chain(uid.get().to_be_bytes());
        Self(stable_hash(name.chain(numbers)).cast_signed())
    }

    pub const fn from_stored(key: i64) -> Self {
        Self(key)
    }

    pub const fn get(self) -> i64 {
        self.0
    }
}

impl fmt::Display for BodyKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
