use crate::{
    account::config::ContactsChoice, cache::Cache, domain::folder::Folder,
    domain::per_account::PerAccount, domain::shown::Shown, ui::error::Error, ui::list::all_inboxes,
    ui::list::inbox_view::InboxView, ui::list::search::Search,
    ui::popup::folder_picker::FolderPicker, ui::popup::label_picker::LabelPicker,
    ui::state::showing::Showing, ui::state::ui::Ui,
};

/// Reads the shown Folder from the Cache into `view`, at most `limit`
/// Threads, and the Search under way anew.
pub fn show(
    view: &mut InboxView,
    caches: &PerAccount<Cache>,
    limit: Option<usize>,
) -> Result<(), Error> {
    let mut rows = view.take_rows();
    let rows = match view.folder() {
        Shown::AllInboxes { .. } => {
            let read = all_inboxes::read(caches, view, limit, rows)?;
            read.map(|inboxes| {
                let (since, edge) = inboxes.edge.unzip();
                (inboxes.rows, (since, edge))
            })
        }
        Shown::Folder(folder) => {
            let (account, cache) = (folder.account, &caches[folder.account]);
            let read = cache.thread_rows(&folder.name, limit, &mut rows)?;
            match read {
                Some(held) => {
                    let bottomed = view.bottomed(cache, account, (&folder.name, held))?;
                    Some((rows, (None, (!bottomed).then_some(account))))
                }
                None => None,
            }
        }
        // Local Drafts opens over the Message List and never shows in it.
        Shown::LocalDrafts => None,
    };

    if let Some((rows, edge)) = rows {
        view.show(rows, edge, caches)?;
    }

    view.research(caches)?;
    Ok(())
}

/// Shows `folder` in the Message List, from the Cache, unless it is shown
/// already; true when it was not, for the sync connection to follow.
pub fn switch(ui: &mut Ui, caches: &PerAccount<Cache>, folder: Shown) -> Result<bool, Error> {
    if folder.same(ui.view.folder()) {
        return Ok(false);
    }

    ui.screen.list();
    ui.view.switch(folder);
    show(&mut ui.view, caches, None)?;
    Ok(true)
}

/// Every Account's Folders, each Account's in the Folder Picker's order.
pub fn folders(caches: &PerAccount<Cache>) -> Result<Vec<Folder>, Error> {
    let mut folders = Vec::new();
    for cache in caches.values() {
        folders.extend(cache.folders()?);
    }

    Ok(folders)
}

pub fn relist(ui: &mut Ui, caches: &PerAccount<Cache>) -> Result<(), Error> {
    if let Some(picker) = ui.screen.over.get_mut::<FolderPicker>() {
        picker.reload(folders(caches)?, ui.view.folder());
    }

    if let Some(picker) = ui.screen.over.get_mut::<LabelPicker>() {
        picker.reload(caches[picker.account].labels()?);
    }

    Ok(())
}

/// Types the Query of a new Search over the whole Cache, or of the one under way.
pub fn start_search(
    ui: &mut Ui,
    caches: &PerAccount<Cache>,
    contacts: ContactsChoice,
) -> Result<(), Error> {
    if ui.view.start_search(caches, contacts)? {
        ui.screen.showing = Showing::Query;
    }

    Ok(())
}

/// Edits the Query as typed, which leaves the menu, asks the Cache for it
/// anew, and suggests for its last word. The menu goes before the Cache
/// is asked, so a failed read leaves none suggested for the Query before.
pub fn type_query(
    ui: &mut Ui,
    caches: &PerAccount<Cache>,
    edit: impl FnOnce(&mut Search) -> bool,
) -> Result<(), Error> {
    ui.view.close_menu();
    ui.screen.showing = Showing::Query;
    ui.view.edit_query(caches, edit)?;
    accept(ui, caches)
}

/// Lists what the last row of the Search counts in Trash and Spam, by the
/// operators it writes into the Query.
pub fn list_left_out(ui: &mut Ui, caches: &PerAccount<Cache>) -> Result<(), Error> {
    ui.view.edit_query(caches, Search::list_left_out)?;
    Ok(())
}

/// Leaves the menu on the suggestion written in, suggesting for it: after
/// `from:`, the Correspondents.
pub fn accept(ui: &mut Ui, caches: &PerAccount<Cache>) -> Result<(), Error> {
    ui.screen.showing = Showing::Query;
    ui.view.suggest(caches)?;
    Ok(())
}

/// Writes the menu's next suggestion, or its previous, into the Query, and
/// goes into the menu.
pub fn complete(ui: &mut Ui, caches: &PerAccount<Cache>, forward: bool) -> Result<(), Error> {
    ui.view
        .edit_query(caches, |search| search.complete(forward))?;
    let selected = ui.view.search().and_then(|s| s.completion().selected());
    if selected.is_some() {
        ui.screen.showing = Showing::Menu;
    }

    Ok(())
}
