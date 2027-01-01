use crate::{
    mail::refresh,
    mail::steering::Ask,
    ui::error::Error,
    ui::input::keymap::Direction,
    ui::input::step::Steer,
    ui::list::folder_show::{
        accept, complete, folders, list_left_out, start_search, switch, type_query,
    },
    ui::list::labelling,
    ui::list::marking::{mark_read, mark_unread},
    ui::list::moving,
    ui::list::starring::star,
    ui::popup::folder_picker::FolderPicker,
    ui::react::undoing,
    ui::state::ui::Ui,
    ui::world::World,
};

/// Opens the Folder Picker as the Cache last saw the Folders, starts or
/// edits a Search, shows the Folder picked, or marks, moves, labels or
/// restores Messages, asking the sync connection to follow.
pub fn steer(steer: Steer, ui: &mut Ui, world: World) -> Result<(), Error> {
    let (caches, asks) = (world.caches, world.asks);
    // Signed out, nothing syncs and the ask is dropped.
    match steer {
        Steer::Folders => {
            let folders = folders(caches)?;
            let view = &ui.view;
            let picker = FolderPicker::new(folders, view.folder(), view.accounts());
            ui.screen.over.open(picker);
            for account in caches.ids() {
                asks.send(account, Ask::ListFolders);
            }
        }
        Steer::Show(folder) => {
            if switch(ui, caches, folder)? {
                for account in caches.ids() {
                    if let Some(shown) = ui.view.folder().of(account) {
                        asks.send(account, Ask::Show(shown.clone()));
                    }
                }
            }
        }
        Steer::Read(thread) => {
            mark_read(ui, world)?;
            if let Some((account, id)) = thread {
                asks.send(account, Ask::Thread(id));
            }
        }
        Steer::MarkUnread => mark_unread(ui, world)?,
        Steer::Star => star(ui, world)?,
        Steer::Delete => moving::delete(ui, world)?,
        Steer::Archive => moving::archive(ui, world)?,
        Steer::Pick => moving::pick(ui, world)?,
        Steer::MoveTo(folder) => moving::move_to(ui, world, &folder)?,
        Steer::PickLabels => labelling::pick(ui, world)?,
        Steer::Label(account, changes) => labelling::label(ui, world, account, &changes)?,
        Steer::Undo => undoing::undo(ui, world)?,
        Steer::Refresh => {
            for account in caches.ids() {
                asks.send(account, Ask::Refresh);
            }

            refresh::ask();
        }
        Steer::Search => start_search(ui, caches, world.contacts)?,
        Steer::Edit(change) => type_query(ui, caches, |search| search.edit(change))?,
        Steer::Complete(direction) => complete(ui, caches, matches!(direction, Direction::Down))?,
        Steer::Accept => accept(ui, caches)?,
        Steer::LeftOut => list_left_out(ui, caches)?,
    }

    Ok(())
}
