use std::io;

use crate::{
    compose::accounts::Accounts, compose::draft_file, compose::draft_notes::DraftNotes,
    compose::from_line, compose::mailto::Mailto, domain::per_account::AccountId,
};

/// A Compose's Draft before its file is written.
pub struct Opening {
    pub text: String,
    /// What the file holds left untouched, so dropped once the editor exits.
    pub template: String,
    pub notes: DraftNotes,
    /// The signature it holds, or why that did not read.
    pub signature: io::Result<Option<String>>,
}

impl Opening {
    /// From the Account `from`: its `From:` line and signature, and what a
    /// `link` fills.
    pub fn compose(accounts: Accounts, from: Option<AccountId>, link: Option<&Mailto>) -> Self {
        let signature = from.map_or(Ok(None), |from| accounts.outgoing(from).signature());
        let signed = signature.as_ref().ok().and_then(Option::as_deref);
        let head = from.map_or_else(String::new, |from| from_line::line(accounts, from));
        let template = format!("{head}{}", draft_file::template(signed));
        let text = link.map_or_else(
            || template.clone(),
            |link| format!("{head}{}", link.draft(signed)),
        );
        let account = from.and_then(|from| accounts.noted(from));
        Self {
            text,
            template,
            notes: DraftNotes {
                account: account.map(str::to_owned),
                answering: None,
            },
            signature,
        }
    }
}
