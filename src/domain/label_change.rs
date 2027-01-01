use crate::domain::{body_key::BodyKey, label_folder::LabelFolder};

/// One Label put on a Gmail Message, or taken off, for the server.
#[derive(Clone, PartialEq, Eq)]
pub struct LabelChange {
    pub key: BodyKey,
    pub label: LabelFolder,
    pub added: bool,
}

impl LabelChange {
    pub fn undone(self) -> Self {
        Self {
            added: !self.added,
            ..self
        }
    }
}
