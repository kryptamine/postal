use crate::{
    cache::Cache,
    domain::folder::{Folder, Role},
    domain::folder_name::FolderName,
    mail::imap::ImapSession,
    mail::sync::Error,
    mail::update::Update,
};

/// The Folder with `role`, listing the Folders first when the Cache knows
/// none.
pub async fn find(
    server: &mut ImapSession,
    cache: &Cache,
    role: Role,
    send: &impl Fn(Update),
) -> Result<Option<FolderName>, Error> {
    let with_role = |cache: &Cache| -> Result<Option<FolderName>, Error> {
        let folders = cache.folders()?;
        Ok(folders
            .into_iter()
            .find(|f| f.role == Some(role))
            .map(|f| f.name))
    };

    if let Some(found) = with_role(cache)? {
        return Ok(Some(found));
    }

    list(server, cache, send).await?;
    with_role(cache)
}

/// Lists the Folders into the Cache, and tells of any Label gone with one.
pub async fn list(
    server: &mut ImapSession,
    cache: &Cache,
    send: &impl Fn(Update),
) -> Result<Vec<Folder<()>>, Error> {
    let listed = server.folders().await?;
    let forgotten = cache.list_folders(&listed)?;
    send(Update::Folders);
    if forgotten {
        send(Update::Inbox);
    }

    Ok(listed)
}
