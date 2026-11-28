use rusqlite::ErrorCode;

/// What an `SQLite` error says of the Cache file.
pub enum Failure {
    /// Its pages do not read as a database.
    Damaged,
    /// The disk takes no more writes: full, failing, read-only, or the file
    /// moved or deleted under the session.
    Unwritable,
    /// Busy, a bad statement, a refused open: nothing wrong with the file.
    Other,
}

impl Failure {
    pub fn of(error: &rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => Self::Damaged,
            Some(ErrorCode::DiskFull | ErrorCode::SystemIoFailure | ErrorCode::ReadOnly) => {
                Self::Unwritable
            }
            _ => Self::Other,
        }
    }
}
