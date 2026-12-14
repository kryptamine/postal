use crate::{
    domain::folder::Role, domain::message::Message, domain::thread::Thread,
    ui::list::matched::Matched,
};

/// One card of the Message List: a Thread among the Messages read, and
/// what a Search adds to it.
pub struct Card<'a> {
    pub messages: &'a [Message],
    pub thread: &'a Thread,
    /// The units the Query matched; `None` outside a Search.
    pub matched: Option<Matched<'a>>,
    /// The Trash or Spam a Search found it in.
    pub aside: Option<Role>,
}
