use crate::{
    domain::flag::Flag, domain::message::Message, ui::error::Error, ui::list::marking::set_flag,
    ui::list::per_account::per_account, ui::state::toast::Toast, ui::state::ui::Ui,
    ui::world::World,
};

/// In Reading, stars the Message at the cursor or takes its Star off. In
/// the Message List, takes the Star off every Message of the selected
/// Thread, or stars its newest when none has one.
pub fn star(ui: &mut Ui, world: World) -> Result<(), Error> {
    if let Some(listing) = ui.view.picked_listing(world.caches)? {
        // Stars those without one; when all have one, takes them off.
        let threads = listing.threads();
        let starred = !threads.iter().all(|t| t.starred);
        let messages = per_account(&listing, |thread| {
            let newest = listing.newest(thread).map(|m| m.body_key);
            listing.stack(thread).filter(move |m| {
                if starred {
                    !thread.starred && Some(m.body_key) == newest
                } else {
                    m.starred
                }
            })
        });
        let changed = set_flag(ui, world, &messages, (Flag::Starred, starred))?;
        ui.view.unpick();
        if changed {
            let text = format!("{} {}", threads.len(), done(starred));
            ui.screen.toast = Some(Toast::new(text));
        }

        return Ok(());
    }

    let cursor = ui.screen.showing.cursor();
    let Some(message) = ui.view.at_cursor(cursor) else {
        return Ok(());
    };

    let Some(at) = message.on_server() else {
        ui.screen.toast = Some(Toast::new("only in another Folder"));
        return Ok(());
    };

    let account = message.account;
    let (messages, starred) = if cursor.is_some() {
        (vec![at], !message.starred)
    } else {
        let held = ui.view.stack().filter(|m| m.starred);
        let held: Vec<_> = held.filter_map(Message::on_server).collect();
        if held.is_empty() {
            (vec![at], true)
        } else {
            (held, false)
        }
    };

    if set_flag(ui, world, &[(account, messages)], (Flag::Starred, starred))? {
        ui.screen.toast = Some(Toast::new(done(starred)));
    }

    Ok(())
}

const fn done(starred: bool) -> &'static str {
    if starred { "starred" } else { "unstarred" }
}
