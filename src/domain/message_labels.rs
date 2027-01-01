use crate::domain::{body_key::BodyKey, labels::Labels};

/// The Labels the server gave a Message, which every copy of it shares
/// under `body_key`.
pub struct MessageLabels {
    pub body_key: BodyKey,
    pub labels: Labels,
}
