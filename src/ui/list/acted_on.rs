use crate::{
    domain::body_key::BodyKey, domain::listing::Listing, domain::message::Message,
    ui::list::inbox_view::InboxView,
};

/// The Messages a key acts on: those of every Pick, or the one at the
/// `cursor` of Reading, in whatever Folder it is, or the selected Thread's.
pub fn acted_on<'a>(
    view: &'a InboxView,
    picked: Option<&'a Listing>,
    cursor: Option<BodyKey>,
) -> Vec<&'a Message> {
    let listed = |m: &&Message| m.folder.is_some();
    match (picked, cursor) {
        (Some(listing), _) => {
            let stacks = listing.threads().iter().flat_map(|t| listing.stack(t));
            stacks.filter(listed).collect()
        }
        (None, Some(cursor)) => view.stack().filter(|m| m.body_key == cursor).collect(),
        (None, None) => view.stack().filter(listed).collect(),
    }
}
