use crate::{
    domain::listing::Listing, domain::message::Message, domain::message_ref::MessageRef,
    domain::per_account::AccountId, domain::thread::Thread,
};

/// The Messages `each` names of every Thread of `listing` that are on the
/// server, grouped by Account.
pub fn per_account<'a, I>(
    listing: &'a Listing,
    each: impl Fn(&'a Thread) -> I,
) -> Vec<(AccountId, Vec<MessageRef>)>
where
    I: Iterator<Item = &'a Message>,
{
    by_account(listing.threads().iter().flat_map(each))
}

/// `messages` that are on the server, grouped by Account.
pub fn by_account<'a>(
    messages: impl Iterator<Item = &'a Message>,
) -> Vec<(AccountId, Vec<MessageRef>)> {
    let mut accounts: Vec<(AccountId, Vec<MessageRef>)> = Vec::new();
    for message in messages {
        let Some(at) = message.on_server() else {
            continue;
        };

        match accounts.iter_mut().find(|(of, _)| *of == message.account) {
            Some((_, held)) => held.push(at),
            None => accounts.push((message.account, vec![at])),
        }
    }

    accounts
}
