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
    /// The shown Folder's path, whose Label goes without saying; `None` in
    /// a Search.
    pub folder: Option<&'a str>,
}

impl Card<'_> {
    /// Those to show: all but the shown Folder's own.
    pub fn labels(&self) -> impl Iterator<Item = &str> + Clone {
        let labels = self.thread.labels.iter();
        labels.filter(|&label| Some(label) != self.folder)
    }

    pub fn newest(&self) -> &Message {
        &self.messages[self.thread.newest()]
    }

    pub fn oldest(&self) -> &Message {
        &self.messages[self.thread.oldest()]
    }
}
