use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum Error {
    NotInitialized,
    AlreadyInitialized,
    CommitNotFound(String),
    AlreadyOnCommit(String),
    NothingToCommit,
    /// Another minigit process holds the repository lock.
    Locked,
    /// A stored object's content no longer hashes to its name (corruption).
    Corrupt(String),
    /// An I/O error, with the path it happened on when known (see [`IoContext`]).
    Io(Option<PathBuf>, std::io::Error),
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
            Error::Locked => write!(f, "repository is locked by another process (.ref/lock)"),
            Error::Corrupt(h) => {
                write!(f, "object {h} is corrupt (content does not match its hash)")
            }
            Error::Io(Some(path), e) => write!(f, "{}: {e}", path.display()),
            Error::Io(None, e) => write!(f, "{e}"),
            Error::Path(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(None, e)
    }
}

impl From<std::path::StripPrefixError> for Error {
    fn from(e: std::path::StripPrefixError) -> Self {
        Error::Path(e.to_string())
    }
}

/// Attach the offending path to an I/O `Result`, so errors read
/// `.ref/index: No such file or directory` instead of a bare message.
pub trait IoContext<T> {
    fn at(self, path: &Path) -> Result<T>;
}

impl<T> IoContext<T> for std::io::Result<T> {
    fn at(self, path: &Path) -> Result<T> {
        self.map_err(|e| Error::Io(Some(path.to_path_buf()), e))
    }
}
