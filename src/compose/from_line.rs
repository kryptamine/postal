use std::{io, path::Path};

use lettre::message::Mailbox;

use crate::{
    compose::accounts::Accounts, compose::draft, compose::draft_file,
    compose::draft_notes::DraftNotes, domain::per_account::AccountId,
};

/// The `From:` line a new Draft of `account` opens on; none with one
/// Account, which every Draft goes out from.
pub fn line(accounts: Accounts, account: AccountId) -> String {
    if accounts.several() {
        format!("From: {}\n", accounts.outgoing(account).from())
    } else {
        String::new()
    }
}

/// After the editor on the Draft at `path`: when its `From:` names another
/// Account, `notes` name it too, and its signature takes the place of the
/// one before. A `From:` that names none is left for the preview to refuse.
pub fn follow(accounts: Accounts, path: &Path, notes: &mut DraftNotes) -> io::Result<()> {
    let text = std::fs::read_to_string(path)?;
    let from = draft::header(&text, "From").and_then(|from| from.parse::<Mailbox>().ok());
    let Some(chosen) = from.and_then(|from| accounts.of(from.email.as_ref())) else {
        return Ok(());
    };

    let before = accounts.place(notes.account.as_deref());
    if before == Some(chosen) {
        return Ok(());
    }

    // A signature that does not read is left as it stands.
    let signature = |account| accounts.outgoing(account).signature().ok().flatten();
    let signed = before.and_then(|before| {
        resigned(
            &text,
            signature(before).as_deref(),
            signature(chosen).as_deref(),
        )
    });

    notes.account = accounts.noted(chosen).map(str::to_owned);
    draft_file::restore(path, signed.as_deref().unwrap_or(&text), notes)
}

/// `text` with the signature block `before` swapped for `after`, or taken
/// out for none; `None` when `text` does not hold `before` as written.
fn resigned(text: &str, before: Option<&str>, after: Option<&str>) -> Option<String> {
    // On a line of its own: the head above it ends in a line break.
    let before = format!("\n{}", before?);
    text.contains(&before)
        .then(|| text.replacen(&before, &format!("\n{}", after.unwrap_or_default()), 1))
}
