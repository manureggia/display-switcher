use thiserror::Error;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Error)]
pub enum Error {
    #[error("profile '{0}' not found")]
    ProfileNotFound(String),
    #[error("profile name must not be empty")]
    EmptyName,
    #[error("display error: {0}")]
    Display(String),
    #[error("audio error: {0}")]
    Audio(String),
    #[error("audio device '{0}' not found or not active")]
    AudioDeviceMissing(String),
    #[error("storage error: {0}")]
    Storage(String),
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Storage(e.to_string())
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Storage(e.to_string())
    }
}
