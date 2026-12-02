use std::fmt;

/// Failure kinds raised while reading, writing or restoring an archive.
#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Corrupt(&'static str),
    NotFound(String),
    /// An input that cannot be represented in the archive format.
    Invalid(&'static str),
    /// An operation declined to proceed; the message names the file concerned.
    Refused(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "io error: {e}"),
            Error::Corrupt(m) => write!(f, "corrupt archive: {m}"),
            Error::Invalid(m) => write!(f, "invalid input: {m}"),
            Error::Refused(m) => write!(f, "refused: {m}"),
            Error::NotFound(n) => write!(f, "no such file in archive: {n}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}
