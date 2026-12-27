use crate::{
    domain::flag::Flag,
    domain::message::Message,
    domain::message_ref::MessageRef,
    domain::per_account::AccountId,
    mail::steering::Ask,
    ui::error::Error,
    ui::list::folder_show::{relist, show},
    ui::list::per_account::per_account,
    ui::state::toast::Toast,
    ui::state::ui::Ui,
    ui::world::World,
};

/// Mark Read on the selected Thread's Messages in their Folders.
pub fn mark_read(ui: &mut Ui, world: World) -> Result<(), Error> {
    let Some(account) = ui.view.stack().next().map(|m| m.account) else {
        return Ok(());
    };

    let unread = ui.view.stack().filter(|m| m.unread);
    let unread = unread.filter_map(Message::on_server).collect();
    set_flag(ui, world, &[(account, unread)], (Flag::Seen, true)).map(drop)
}

/// Mark Unread on the selected Thread's newest Message, or in Reading on
/// the one at the cursor. On the Picks, Read when any is Unread, else
/// Unread on each one's newest Message.
pub fn mark_unread(ui: &mut Ui, world: World) -> Result<(), Error> {
    if let Some(listing) = ui.view.picked_listing(world.caches)? {
        let threads = listing.threads();
        let unread = !threads.iter().any(|t| t.unread);
        let marked = if unread {
            per_account(&listing, |thread| listing.newest(thread).into_iter())
        } else {
            let each = |thread| listing.stack(thread).filter(|m| m.unread);
            per_account(&listing, each)
        };

        let changed = set_flag(ui, world, &marked, (Flag::Seen, !unread))?;
        ui.view.unpick();
        if let Some(key) = ui.view.selected_key().filter(|_| unread) {
            ui.screen.dwell.spare(key);
        }

        let done = if unread { "Unread" } else { "Read" };
        if changed {
            ui.screen.toast = Some(Toast::new(format!("{} marked {done}", threads.len())));
        }

        return Ok(());
    }

    let Ui { view, screen } = &mut *ui;
    let message = view.at_cursor(screen.showing.cursor());

    let Some(message) = message else {
        return Ok(());
    };

    let Some(marked) = message.on_server() else {
        screen.toast = Some(Toast::new("only in another Folder"));
        return Ok(());
    };

    let marked = [(message.account, vec![marked])];
    if let Some(key) = view.selected_key() {
        screen.dwell.spare(key);
    }

    if set_flag(ui, world, &marked, (Flag::Seen, false))? {
        ui.screen.toast = Some(Toast::new("marked Unread"));
    }

    Ok(())
}

/// Sets `flag` on `messages`, by Account, or takes it off, in the Cache and
/// the screen, and asks each sync connection to tell its server; false when
/// none changed.
pub fn set_flag(
    ui: &mut Ui,
    world: World,
    messages: &[(AccountId, Vec<MessageRef>)],
    (flag, added): (Flag, bool),
) -> Result<bool, Error> {
    let mut any = false;
    for (account, messages) in messages {
        if world.caches[*account].set_flag(messages, flag, added)? {
            // Signed out, the change waits in the Cache.
            world.asks.send(*account, Ask::Changes);
            any = true;
        }
    }

    if any {
        show(&mut ui.view, world.caches, None)?;
        relist(ui, world.caches)?;
    }

    Ok(any)
}
