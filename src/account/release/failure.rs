/// Why a Release was not installed.
#[derive(Debug, thiserror::Error)]
pub enum Failure {
    /// Its archive failed its sha256 or its signature: never tried again.
    #[error("{0}")]
    Refused(String),
    /// Anything else, the network or the disk: tried again later.
    #[error("{0}")]
    Missed(String),
}

impl Failure {
    pub fn missed(error: impl std::fmt::Display) -> Self {
        Self::Missed(error.to_string())
    }
}
