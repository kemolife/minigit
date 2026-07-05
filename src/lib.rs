//! # minigit
//!
//! A minimal, content-addressed version-control core. Files are hashed with
//! SHA-256 and stored under `.ref/objects`; snapshots ([`Index`]) map paths to
//! those hashes; commits chain snapshots into history.
//!
//! The library entry point is [`Repo`], which owns the on-disk layout, the
//! object store, and all read/write operations. The `init`/`status`/`commit`/
//! `checkout`/`log` modules are thin command wrappers over it; [`cli`] parses
//! arguments for the binary.
//!
//! ```
//! # let tmp = tempfile::tempdir().unwrap();
//! # let dir = tmp.path();
//! use minigit::Repo;
//!
//! let repo = Repo::init(dir).unwrap();   // create repo + first commit
//! let tree = repo.read_index().unwrap(); // the committed snapshot
//! assert_eq!(tree.iter().count(), 0);    // empty dir → empty tree
//! ```

pub mod checkout;
pub mod cli;
pub mod commit;
pub mod error;
pub mod hash;
pub mod index;
pub mod init;
pub mod log;
pub mod repo;
pub mod status;

// Key types surfaced at the crate root so consumers write `minigit::Repo`
// rather than `minigit::repo::Repo`.
pub use error::{Error, Result};
pub use hash::Hash;
pub use index::{Entry, FileState, FileStatus, Index};
pub use repo::{Commit, Repo};
