use crate::domain::message_ref::MessageRef;

/// Where the server holds a cached Message.
pub struct OnServer {
    pub message: MessageRef,
    /// What the UID was cached under: under another it names another Message.
    pub uid_validity: Option<u32>,
}
