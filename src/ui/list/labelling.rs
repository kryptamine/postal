use crate::{
    domain::folder::Role,
    domain::label_change::LabelChange,
    domain::message::Message,
    domain::message_labels::MessageLabels,
    domain::per_account::AccountId,
    domain::thread::Key,
    mail::steering::Ask,
    ui::error::Error,
    ui::list::acted_on::acted_on,
    ui::list::folder_show::{folders, relist, show},
    ui::popup::label_picker::LabelPicker,
    ui::state::toast::Toast,
    ui::state::ui::Ui,
    ui::state::undo::Undo,
    ui::world::World,
};

/// Opens the Labels of the Messages a Delete would take, or in Reading of
/// the one at the cursor, in whatever Folder it is.
pub fn pick(ui: &mut Ui, world: World) -> Result<(), Error> {
    let picked = ui.view.picked_listing(world.caches)?;
    let Ui { view, screen } = &mut *ui;
    if view.picked_accounts().len() > 1 {
        screen.toast = Some(Toast::new("pick one Account's Threads to label"));
        return Ok(());
    }

    let cursor = screen.showing.cursor();
    let messages = acted_on(view, picked.as_ref(), cursor);
    let Some(first) = messages.first() else {
        return Ok(());
    };

    let account = first.account;
    // Only Gmail names a Message's Thread.
    if first.thread.is_none() {
        screen.toast = Some(Toast::new("only Gmail has Labels"));
        return Ok(());
    }

    let folders = folders(world.caches)?;
    let apart = folders.iter().find(|folder| {
        let held = |m: &&Message| m.folder.as_ref() == Some(&folder.name);
        folder.account == account
            && folder.role.is_some_and(Role::outside_all_mail)
            && messages.iter().any(held)
    });
    if let Some(folder) = apart {
        screen.toast = Some(Toast::new(format!("no Labels in {}", folder.label())));
        return Ok(());
    }

    let messages = messages.iter().map(|m| MessageLabels {
        body_key: m.body_key,
        labels: m.labels.clone(),
    });
    let labels = LabelPicker::new(account, messages.collect(), world.caches[account].labels()?);
    screen.over.open(labels);
    world.asks.send(account, Ask::ListFolders);
    Ok(())
}

/// Makes `changes` on the Messages of `account`, for one Undo to take back.
pub fn label(
    ui: &mut Ui,
    world: World,
    account: AccountId,
    changes: &[LabelChange],
) -> Result<(), Error> {
    let made = world.caches[account].change_labels(changes)?;
    if made.is_empty() {
        ui.screen.toast = Some(Toast::new("nothing to label"));
        return Ok(());
    }

    let thread = ui.view.selected_key();
    ui.view.unpick();
    ui.view.follow_selection();
    reshow(ui, world, account, thread)?;
    ui.screen.toast = Some(Toast::new(format!("{} · u to undo", said(&made))));
    ui.screen.undo.push(Undo::Labels(account, made, thread));
    Ok(())
}

/// Undo of `made`: the opposite changes, the Thread `thread` selected.
pub fn undo(
    ui: &mut Ui,
    world: World,
    account: AccountId,
    (made, thread): (Vec<LabelChange>, Option<Key>),
) -> Result<(), Error> {
    let back: Vec<_> = made.into_iter().map(LabelChange::undone).collect();
    if world.caches[account].change_labels(&back)?.is_empty() {
        ui.screen.toast = Some(Toast::new("nothing to undo"));
        return Ok(());
    }

    reshow(ui, world, account, thread)?;
    if let Some(key) = thread {
        ui.view.select(key);
    }

    ui.screen.toast = Some(Toast::new("Labels restored"));
    Ok(())
}

/// Shows what the Cache holds now, and has the server of `account` told;
/// Reading ends once its `thread` is no longer listed.
fn reshow(ui: &mut Ui, world: World, account: AccountId, thread: Option<Key>) -> Result<(), Error> {
    show(&mut ui.view, world.caches, None)?;
    ui.screen.follow(&ui.view, thread);
    relist(ui, world.caches)?;
    // Signed out, the change waits in the Cache.
    world.asks.send(account, Ask::Changes);
    Ok(())
}

fn said(made: &[LabelChange]) -> String {
    let first = &made[0];
    let one = made
        .iter()
        .all(|c| (&c.label, c.added) == (&first.label, first.added));
    let name = first.label.name();
    match (one, first.added) {
        (false, _) => "Labels changed".to_owned(),
        (true, true) => format!("labeled {name}"),
        (true, false) => format!("took off {name}"),
    }
}
