use tokio::time::Instant;

use crate::{
    cache::Cache,
    compose::outbox::Outbox,
    domain::body_key::BodyKey,
    domain::folder::Folder,
    domain::folder_name::FolderName,
    domain::per_account::{AccountId, PerAccount},
    domain::shown::Shown,
    domain::uid::Uid,
    mail::backfill::Backfill,
    mail::status::Status,
    mail::update::{FetchLink, Update},
    ui::drafts::draft_preview::DraftPreview,
    ui::drafts::local_list::relist_local,
    ui::error::Error,
    ui::list::folder_show::{relist, show, switch},
    ui::list::inbox_view::InboxView,
    ui::preview::previews::Previews,
    ui::state::screen::Screen,
    ui::state::showing::Showing,
    ui::state::toast::Toast,
    ui::state::ui::Ui,
    ui::world::World,
};

/// What one `Update` of `account` from the background work does to the screen.
pub fn apply(
    account: AccountId,
    update: Update,
    ui: &mut Ui,
    world: World,
    previews: &mut Previews,
) -> Result<(), Error> {
    let (caches, outbox) = (world.caches, world.outbox);
    match update {
        Update::Inbox => reshow_inbox(ui, caches)?,
        Update::Folders => relist(ui, caches)?,
        Update::FolderGone(folder) => {
            if ui.view.folder().is(account, &folder) {
                let gone = format!("Folder {} no longer exists", ui.view.folder().label());
                // The sync connection is back on the Inbox already.
                switch(ui, caches, Shown::Folder(Folder::inbox(account)))?;
                ui.screen.toast = Some(Toast::new(gone));
            }

            relist(ui, caches)?;
        }
        Update::Refetched(folder) => refetched(&mut ui.view, previews, account, &folder),
        Update::Bodies(folder, fetched) => previews.fetched(account, &folder, fetched),
        // Taken before the screen: an Attachment and inline images by the
        // parts asked for, arrivals by the Notifier.
        Update::Attachment(_) | Update::Inline(_) | Update::Arrived(_) => {}
        Update::FetchLink(link) => {
            previews.link(account, link);
            if link != FetchLink::Live {
                ui.screen.backfill = None;
            }
        }
        Update::Rendered(key, preview) => previews.rendered(key, preview),
        Update::LaidOut(laid) => {
            if let Some(preview) = ui.screen.over.get_mut::<DraftPreview>() {
                preview.laid(laid);
            }
        }
        Update::Status(status) => ui.screen.set_status(account, status, Instant::now()),
        Update::Backfill(Backfill::Fetching { done, total }) => {
            ui.screen.backfill = Some(Status::Syncing { done, total });
        }
        Update::Backfill(Backfill::Paged {
            folder,
            nothing_below,
        }) => {
            ui.screen.backfill = None;
            paged(&mut ui.view, caches, account, folder, nothing_below)?;
        }
        Update::Indexing(indexing) => ui.screen.indexing[account] = indexing,
        Update::NoFolder(role) => {
            ui.screen.toast = Some(Toast::error(format!("no {} Folder", role.label())));
        }
        Update::LabelRefused(name) => {
            ui.screen.toast = Some(Toast::error(format!("Gmail refused the Label {name}")));
        }
        Update::Unrestored => ui.screen.toast = Some(Toast::error("nothing to undo")),
        Update::Unerased => {
            ui.screen.toast = Some(Toast::error("the server cannot delete forever"));
        }
        Update::Sent => left_outbox(&mut ui.screen, outbox, Toast::new("Sent")),
        Update::Refused => {
            let toast = Toast::error("refused · back in Drafts");
            left_outbox(&mut ui.screen, outbox, toast);
        }
    }

    Ok(())
}

fn left_outbox(screen: &mut Screen, outbox: &Outbox, toast: Toast) {
    screen.undo.forget_sent();
    relist_local(screen, outbox);
    screen.recount(outbox);
    screen.toast = Some(toast);
}

/// The shown Folder again as the Cache reads it now.
fn reshow_inbox(ui: &mut Ui, caches: &PerAccount<Cache>) -> Result<(), Error> {
    let view = &ui.view;
    let thread = view.selected_key();
    let stack: Vec<BodyKey> = match ui.screen.showing {
        Showing::Reading(_) => view.stack().map(|m| m.body_key).collect(),
        Showing::List | Showing::Query | Showing::Menu => Vec::new(),
    };

    show(&mut ui.view, caches, None)?;
    let Ui { view, screen } = &mut *ui;
    // Reading belongs to the Thread it was opened on.
    if !screen.follow(view, thread)
        && !view.stack().map(|m| m.body_key).eq(stack.iter().copied())
        && let Some(reading) = screen.showing.reading_mut()
    {
        reading.joined(view.stack().filter(|m| !stack.contains(&m.body_key)));
    }

    relist(ui, caches)
}

/// `folder` has other UIDs now: what was known by the old ones goes.
fn refetched(
    view: &mut InboxView,
    previews: &mut Previews,
    account: AccountId,
    folder: &FolderName,
) {
    view.refetched(account, folder);
    previews.refetched(account, folder);
}

/// A page of older Messages of `folder` of `account` is in; the server had
/// nothing below `nothing_below` when it says so.
fn paged(
    view: &mut InboxView,
    caches: &PerAccount<Cache>,
    account: AccountId,
    folder: FolderName,
    nothing_below: Option<Uid>,
) -> Result<(), Error> {
    view.paged(account, folder, nothing_below);

    // In All Inboxes, an Account with nothing older sets no edge (ADR 0014).
    show(view, caches, None)
}
