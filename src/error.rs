use std::fmt;

#[derive(Debug)]
pub enum Error {
    NotInitialized,
    AlreadyInitialized,
    CommitNotFound(String),
    AlreadyOnCommit(String),
    NothingToCommit,
    Io(std::io::Error),
    Path(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::NotInitialized => write!(f, "not a minigit repository (run `init` first)"),
            Error::AlreadyInitialized => write!(f, "already initialized"),
            Error::CommitNotFound(h) => write!(f, "commit {h} not found"),
            Error::AlreadyOnCommit(h) => write!(f, "already on commit {h}"),
            Error::NothingToCommit => write!(f, "nothing to commit"),
            Error::Io(e) => write!(f, "{e}"),
            Error::Path(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

impl From<std::path::StripPrefixError> for Error {
    fn from(e: std::path::StripPrefixError) -> Self {
        Error::Path(e.to_string())
    }
}
