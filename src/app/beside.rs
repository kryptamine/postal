use std::error::Error;

use crate::{
    account::config::Config,
    account::xdg,
    compose::accounts::Accounts,
    compose::draft_file,
    compose::editor,
    compose::from_line,
    compose::mailto::Mailto,
    compose::notes,
    compose::opening::Opening,
    domain::per_account::PerAccount,
    mail::sync_lock::{Kind, SyncLock},
};

/// `postal <link>` with no TUI open: the lock the TUI it starts holds.
pub struct Linked {
    pub lock: SyncLock,
    pub link: Mailto,
}

/// `None` once `link` is composed beside the TUI already open, which holds
/// the lock (ADR 0033).
pub fn open(link: Mailto) -> Result<Option<Linked>, Box<dyn Error>> {
    match SyncLock::try_take(Kind::Tui)? {
        Some(lock) => Ok(Some(Linked { lock, link })),
        None => compose(&link).map(|()| None),
    }
}

/// The Draft `link` fills, from the first Account, written beside an open
/// TUI and edited in `$EDITOR`; the TUI lists it in Local Drafts. A Draft
/// needs no lock, as it sits outside the Cache (ADR 0013).
#[expect(
    clippy::print_stderr,
    reason = "beside the TUI, stderr reaches the user"
)]
fn compose(link: &Mailto) -> Result<(), Box<dyn Error>> {
    let configs: PerAccount<Config> = Config::load(&xdg::config_dir()?.join("config.toml"))?
        .into_iter()
        .collect();
    let accounts = Accounts(&configs);
    let opening = Opening::compose(accounts, accounts.place(None), Some(link));
    let (notes, signature) = (opening.notes, opening.signature);
    let path = draft_file::create(&draft_file::dir()?, &opening.text)?;
    draft_file::note(&path, &notes)?;
    editor::edit_draft(&path, &accounts.editor_env(notes.account.as_deref()))?;
    if let Err(error) = from_line::resign(accounts, &path) {
        eprintln!("postal: could not sign the Draft as its From names: {error}");
    }

    if let Err(error) = &signature {
        eprintln!("postal: could not read the signature: {error}");
    }

    if link.dropped_bcc {
        eprintln!("postal: the link's Bcc is dropped: a Draft has none");
    }

    if draft_file::untouched(&path, &opening.template) {
        notes::remove_message(&path)?;
        eprintln!("postal: empty Draft dropped");
    }

    Ok(())
}
