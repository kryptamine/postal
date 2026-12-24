use tokio::time::Instant;

use crate::{
    cache::{Cache, Goal},
    domain::body_key::BodyKey,
    domain::folder::{Folder, Role},
    domain::folder_name::FolderName,
    domain::message::Message,
    domain::message_ref::MessageRef,
    domain::per_account::{AccountId, PerAccount},
    domain::thread::Key,
    mail::steering::Ask,
    ui::error::Error,
    ui::list::folder_show::{folders, relist, show},
    ui::list::per_account::per_account,
    ui::popup::folder_picker::FolderPicker,
    ui::state::toast::Toast,
    ui::state::ui::Ui,
    ui::state::undo::Undo,
    ui::world::World,
};

/// The Messages a first Delete Forever named, erased by a second before
/// `until` that names the same.
pub struct Armed {
    taken: Vec<(AccountId, Vec<MessageRef>)>,
    until: Instant,
}

/// Delete on the selected Thread's Messages in their Folders, or in
/// Reading on the one at the cursor; on Messages all in Trash, as a
/// Search shows them too, Delete Forever.
pub fn delete(ui: &mut Ui, world: World) -> Result<(), Error> {
    let Some(taken) = taken(ui, world)? else {
        return Ok(());
    };

    if taken.all_in(world.caches, Role::Trash)? {
        return erase(ui, world, taken);
    }

    take(ui, world, &taken, &Goal::Role(Role::Trash), "deleted")
}

/// Erases `taken` once asked twice, as no Undo brings it back.
fn erase(ui: &mut Ui, world: World, taken: Taken) -> Result<(), Error> {
    let armed = ui.screen.erasing.take();
    if !armed.is_some_and(|armed| armed.until > Instant::now() && armed.taken == taken.taken) {
        let toast = Toast::new("Backspace again to delete forever");
        let until = toast.until;
        ui.screen.toast = Some(toast);
        ui.screen.erasing = Some(Armed {
            taken: taken.taken,
            until,
        });

        return Ok(());
    }

    // Nothing brings it back: its Undo is dropped.
    if sent(ui, world, &taken, &Goal::Erase)?.is_some() {
        ui.screen.toast = Some(Toast::new(taken.said("deleted forever")));
    }

    Ok(())
}

/// Archive, as `delete` takes Messages to Trash; on Gmail into All Mail.
pub fn archive(ui: &mut Ui, world: World) -> Result<(), Error> {
    if matches!(ui.view.shown_role(), Some(Role::Archive | Role::All)) {
        ui.screen.toast = Some(Toast::new("already archived"));
        return Ok(());
    }

    let Some(taken) = taken(ui, world)? else {
        return Ok(());
    };

    take(ui, world, &taken, &Goal::Role(Role::Archive), "archived")
}

/// Opens the Folder Picker on the Folders of the selected Thread's Account,
/// or of the Picks', to move their Messages to the Folder picked.
pub fn pick(ui: &mut Ui, world: World) -> Result<(), Error> {
    let Ui { view, screen } = ui;
    if view.shown_role() == Some(Role::All) {
        screen.toast = Some(Toast::new("All Mail keeps every Message"));
        return Ok(());
    }

    let accounts = view.picked_accounts();
    if accounts.len() > 1 {
        screen.toast = Some(Toast::new("pick one Account's Threads to move"));
        return Ok(());
    }

    let first = || view.stack().next().map(|m| m.account);
    let Some(account) = accounts.into_iter().next().or_else(first) else {
        return Ok(());
    };

    let picker = FolderPicker::moving(folders(world.caches)?, view.folder(), account);
    screen.over.open(picker);
    world.asks.send(account, Ask::ListFolders);
    Ok(())
}

/// Moves the Messages `delete` would take to `folder`.
pub fn move_to(ui: &mut Ui, world: World, folder: &Folder) -> Result<(), Error> {
    let Some(taken) = taken(ui, world)? else {
        return Ok(());
    };

    let done = format!("moved to {}", folder.label());
    take(ui, world, &taken, &Goal::Folder(folder.name.clone()), &done)
}

/// What an action takes, and how many Picked Threads it holds.
struct Taken {
    taken: Vec<(AccountId, Vec<MessageRef>)>,
    threads: Option<usize>,
}

impl Taken {
    /// `done`, counting the Picked Threads.
    fn said(&self, done: &str) -> String {
        self.threads
            .map_or_else(|| done.to_owned(), |threads| format!("{threads} {done}"))
    }

    /// Whether every Message is in a Folder of `role`.
    fn all_in(&self, caches: &PerAccount<Cache>, role: Role) -> Result<bool, Error> {
        for (account, messages) in &self.taken {
            let folders = caches[*account].folders()?;
            let held = |name: &FolderName| {
                folders
                    .iter()
                    .any(|f| f.name == *name && f.role == Some(role))
            };
            if !messages.iter().all(|message| held(&message.folder)) {
                return Ok(false);
            }
        }

        Ok(true)
    }
}

/// Takes `taken` to `goal`, for one Undo to bring back; `done` says so.
fn take(ui: &mut Ui, world: World, taken: &Taken, goal: &Goal, done: &str) -> Result<(), Error> {
    if let Some(undo) = sent(ui, world, taken, goal)? {
        ui.screen.undo.push(undo);
        let toast = format!("{} · u to undo", taken.said(done));
        ui.screen.toast = Some(Toast::new(toast));
    }

    Ok(())
}

/// The selected Thread's Messages, or in Reading the one at the cursor, or
/// those of every Pick; `None` when there are none.
fn taken(ui: &mut Ui, world: World) -> Result<Option<Taken>, Error> {
    let picked = ui.view.picked_listing(world.caches)?;
    let Ui { view, screen } = &mut *ui;
    if let Some(listing) = &picked {
        let each = |thread| listing.stack(thread);
        return Ok(Some(Taken {
            taken: per_account(listing, each),
            threads: Some(listing.threads().len()),
        }));
    }

    let cursor = screen.showing.cursor();
    let taken = shown(view.stack(), cursor);
    if taken.is_none() && cursor.is_some() {
        screen.toast = Some(Toast::new("only in another Folder"));
    }

    Ok(taken.map(|taken| Taken {
        taken: vec![taken],
        threads: None,
    }))
}

/// Queues `taken` to `goal`, out of the Message List at once; returns
/// the Undo of it, `None` when no row moved.
fn sent(ui: &mut Ui, world: World, taken: &Taken, goal: &Goal) -> Result<Option<Undo>, Error> {
    let caches = world.caches;
    let Ui { view, screen } = &mut *ui;
    let mut batches = Vec::new();
    for (account, messages) in &taken.taken {
        if let Some(batch) = caches[*account].move_to(messages, goal)? {
            batches.push((*account, batch));
        }
    }

    if batches.is_empty() {
        screen.toast = Some(Toast::new("nothing to move"));
        return Ok(None);
    }

    let thread = view.selected_key();
    view.unpick();
    view.follow_selection();
    show(view, caches, None)?;
    screen.follow(view, thread);

    relist(ui, caches)?;
    for &(account, _) in &batches {
        // Signed out, the move waits in the Cache.
        world.asks.send(account, Ask::Changes);
    }

    Ok(Some(Undo::Move(batches, thread)))
}

/// The Messages of `stack` on the server, or only the one at `cursor`,
/// with their Account; `None` when there are none.
fn shown<'a>(
    stack: impl Iterator<Item = &'a Message> + Clone,
    cursor: Option<BodyKey>,
) -> Option<(AccountId, Vec<MessageRef>)> {
    // A Thread never spans Accounts.
    let account = stack.clone().next()?.account;
    let messages: Vec<_> = stack
        .filter(|m| cursor.is_none_or(|cursor| m.body_key == cursor))
        .filter_map(Message::on_server)
        .collect();
    (!messages.is_empty()).then_some((account, messages))
}

/// Undo of a move: each Account's `batches` back where they were, the
/// Thread `thread` selected.
pub fn undo(
    ui: &mut Ui,
    world: World,
    batches: Vec<(AccountId, i64)>,
    thread: Option<Key>,
) -> Result<(), Error> {
    let (caches, Ui { view, screen }) = (world.caches, &mut *ui);
    let mut restored = Vec::new();
    for (account, batch) in batches {
        let folders = caches[account].undo(batch)?;
        if !folders.is_empty() {
            restored.push((account, folders));
        }
    }

    if restored.is_empty() {
        screen.toast = Some(Toast::new("nothing to undo"));
        return Ok(());
    }

    show(view, caches, None)?;
    if let Some(key) = thread {
        screen.follow(view, thread);
        view.select(key);
    }

    relist(ui, caches)?;
    for (account, _) in &restored {
        world.asks.send(*account, Ask::Changes);
    }

    let Ui { view, screen } = ui;
    let shown = restored.iter().any(|(account, folders)| {
        let shown = view.folder().of(*account);
        shown.is_some_and(|shown| folders.iter().any(|f| f == shown))
    });

    let here = view.searching() || shown;
    screen.toast = Some(if here {
        Toast::new("restored")
    } else {
        let (account, folders) = &restored[0];
        let folder = caches[*account].folder(&folders[0])?;
        Toast::new(format!("restored to {}", folder.label()))
    });
    Ok(())
}
