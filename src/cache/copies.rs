/// The `message` row of UID `?3` of Folder `?2` of Account `?1`, whose body
/// key `?4` must be, and Gmail's copies of it. The index is named, as the
/// planner takes `message_by_arrival` and reads every row of the Account.
pub const COPIES: &str = "rowid IN (
    SELECT rowid FROM message INDEXED BY message_by_body
    WHERE account = ?1 AND body_key = ?4
      AND (thread IS NOT NULL OR (mailbox = ?2 AND uid = ?3)))";
