use crate::domain::{address::Address, folder_name::FolderName};

/// Where fetched rows come from: `folder` under this `uid_validity`, of the
/// Account whose address is `email`.
#[derive(Clone, Copy)]
pub struct Origin<'a> {
    pub folder: &'a FolderName,
    pub uid_validity: u32,
    pub email: &'a Address,
}
