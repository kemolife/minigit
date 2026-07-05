use std::path::Path;

use crate::error::Result;
use crate::repo::Repo;

pub use crate::index::FileStatus;

/// Compare the working tree against the saved index. Read-only: scanning does
/// not touch the object store.
pub fn status(dir: &Path) -> Result<Vec<FileStatus>> {
    let repo = Repo::discover(dir)?;
    let saved = repo.read_index()?;
    let working = repo.scan_worktree(false)?;
    Ok(saved.diff(&working))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::FileState;
    use crate::init::init;
    use std::fs;
    use std::path::Path;
    use tempfile::tempdir;

    #[test]
    fn clean_repo_returns_empty() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("file.txt"), "content").unwrap();
        init(tmp.path()).unwrap();
        let result = status(tmp.path()).unwrap();
        assert!(result.is_empty());
    }

    #[test]
    fn detects_new_file() {
        let tmp = tempdir().unwrap();
        init(tmp.path()).unwrap();
        fs::write(tmp.path().join("new.txt"), "content").unwrap();
        let result = status(tmp.path()).unwrap();
        assert!(
            result
                .iter()
                .any(|s| s.path == Path::new("new.txt") && s.state == FileState::Added)
        );
    }

    #[test]
    fn detects_modified_file() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("file.txt"), "original").unwrap();
        init(tmp.path()).unwrap();
        fs::write(tmp.path().join("file.txt"), "modified").unwrap();
        let result = status(tmp.path()).unwrap();
        assert!(
            result
                .iter()
                .any(|s| s.path == Path::new("file.txt") && s.state == FileState::Modified)
        );
    }

    #[test]
    fn detects_deleted_file() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("file.txt"), "content").unwrap();
        init(tmp.path()).unwrap();
        fs::remove_file(tmp.path().join("file.txt")).unwrap();
        let result = status(tmp.path()).unwrap();
        assert!(
            result
                .iter()
                .any(|s| s.path == Path::new("file.txt") && s.state == FileState::Deleted)
        );
    }

    #[test]
    fn clean_with_nested_file() {
        let tmp = tempdir().unwrap();
        fs::create_dir(tmp.path().join("src")).unwrap();
        fs::write(tmp.path().join("src/main.rs"), "fn main() {}").unwrap();
        init(tmp.path()).unwrap();
        assert!(status(tmp.path()).unwrap().is_empty());
    }

    #[test]
    fn detects_modified_nested_file() {
        let tmp = tempdir().unwrap();
        fs::create_dir(tmp.path().join("src")).unwrap();
        fs::write(tmp.path().join("src/main.rs"), "v1").unwrap();
        init(tmp.path()).unwrap();
        fs::write(tmp.path().join("src/main.rs"), "v2").unwrap();
        let result = status(tmp.path()).unwrap();
        assert!(
            result
                .iter()
                .any(|s| s.path == Path::new("src/main.rs") && s.state == FileState::Modified)
        );
    }

    #[test]
    fn detects_new_nested_file() {
        let tmp = tempdir().unwrap();
        init(tmp.path()).unwrap();
        fs::create_dir(tmp.path().join("src")).unwrap();
        fs::write(tmp.path().join("src/new.rs"), "new").unwrap();
        let result = status(tmp.path()).unwrap();
        assert!(
            result
                .iter()
                .any(|s| s.path == Path::new("src/new.rs") && s.state == FileState::Added)
        );
    }

    #[test]
    fn ignores_refignore_patterns() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join(".refignore"), "target\n").unwrap();
        init(tmp.path()).unwrap();
        fs::create_dir(tmp.path().join("target")).unwrap();
        fs::write(tmp.path().join("target/big.bin"), "junk").unwrap();
        // ignored files never show as changes
        assert!(status(tmp.path()).unwrap().is_empty());
    }
}
