use std::{io, path::Path};

use crate::{
    compose::accounts::Accounts, compose::draft, compose::draft_file,
    domain::per_account::AccountId,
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

/// After the editor on the Draft at `path`: when its `From:` names an
/// Account whose signature it lacks, that signature takes the place of
/// another Account's. A `From:` that names none is left for the preview.
pub fn resign(accounts: Accounts, path: &Path) -> io::Result<()> {
    let text = std::fs::read_to_string(path)?;
    let Some(chosen) = draft::from_address(&text).and_then(|from| accounts.of(&from)) else {
        return Ok(());
    };

    // On a line of its own, as the head above it ends in a line break; a
    // signature that does not read is left as it stands.
    let block = |account| {
        let signature = accounts.outgoing(account).signature().ok().flatten();
        signature.map(|signature| format!("\n{signature}"))
    };
    let after = block(chosen);
    if after.as_ref().is_some_and(|after| text.contains(after)) {
        return Ok(());
    }

    let others = accounts.0.iter().filter(|&(account, _)| account != chosen);
    let mut blocks = others.filter_map(|(account, _)| block(account));
    let Some(before) = blocks.find(|before| text.contains(before)) else {
        return Ok(());
    };

    let after = after.unwrap_or_else(|| "\n".to_owned());
    draft_file::write(path, &text.replacen(&before, &after, 1))
}
