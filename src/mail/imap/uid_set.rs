use crate::domain::uid::Uid;

/// `uids` as a command names them: a sequence set, comma-separated.
pub fn uid_set(uids: &[Uid]) -> String {
    uids.iter()
        .map(Uid::to_string)
        .collect::<Vec<_>>()
        .join(",")
}
