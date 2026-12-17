use crate::domain::message::Message;

pub struct Inbox {
    /// Newest first.
    pub messages: Vec<Message>,
    /// Messages of their Threads found in other Folders, oldest first.
    pub elsewhere: Vec<Message>,
}
