use std::path::Path;

use crate::error::{Error, Result};
use crate::repo::Repo;

pub fn apply(dir: &Path, message: &str) -> Result<()> {
    let repo = Repo::discover(dir)?;
    let _lock = repo.lock()?; // block concurrent mutators; released on return
    let saved = repo.read_index()?;
    // one walk: hashes and stores every file exactly once
    let working = repo.scan_worktree(true)?;

    if saved.diff(&working).is_empty() {
        return Err(Error::NothingToCommit);
    }

    repo.write_index(&working)?;
    repo.write_commit(&working, message)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::init::init;
    use crate::status;
    use std::fs;
    use tempfile::tempdir;

    fn read_head(dir: &Path) -> String {
        fs::read_to_string(dir.join(".ref/HEAD")).unwrap()
    }

    #[test]
    fn errors_when_not_initialized() {
        let tmp = tempdir().unwrap();
        assert!(apply(tmp.path(), "msg").is_err());
    }

    #[test]
    fn errors_when_nothing_changed() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("file.txt"), "content").unwrap();
        init(tmp.path()).unwrap();
        assert!(apply(tmp.path(), "msg").is_err());
    }

    #[test]
    fn updates_index_after_change() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("file.txt"), "original").unwrap();
        init(tmp.path()).unwrap();
        fs::write(tmp.path().join("file.txt"), "changed").unwrap();
        apply(tmp.path(), "msg").unwrap();
        assert!(status::status(tmp.path()).unwrap().is_empty());
    }

    #[test]
    fn moves_head_to_new_commit() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("file.txt"), "original").unwrap();
        init(tmp.path()).unwrap();
        let head_before = read_head(tmp.path());
        fs::write(tmp.path().join("file.txt"), "changed").unwrap();
        apply(tmp.path(), "msg").unwrap();
        let head_after = read_head(tmp.path());
        assert_ne!(head_before, head_after);
    }

    #[test]
    fn creates_commit_dir_with_message() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("file.txt"), "original").unwrap();
        init(tmp.path()).unwrap();
        fs::write(tmp.path().join("file.txt"), "changed").unwrap();
        apply(tmp.path(), "my message").unwrap();
        let head = read_head(tmp.path());
        let commit_dir = tmp.path().join(".ref/commits").join(&head);
        let msg = fs::read_to_string(commit_dir.join("message")).unwrap();
        assert_eq!(msg, "my message");
    }

    #[test]
    fn stores_changed_content_in_objects() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("file.txt"), "original").unwrap();
        init(tmp.path()).unwrap();
        fs::write(tmp.path().join("file.txt"), "changed").unwrap();
        apply(tmp.path(), "msg").unwrap();
        let index = fs::read_to_string(tmp.path().join(".ref/index")).unwrap();
        // line format is `<mode> <path>:<hash>` — hash is the last colon field
        let hash = index
            .lines()
            .find(|l| l.contains(" file.txt:"))
            .and_then(|l| l.rsplit_once(':'))
            .map(|(_, h)| h)
            .unwrap();
        let object = fs::read_to_string(tmp.path().join(".ref/objects").join(hash)).unwrap();
        assert_eq!(object, "changed");
    }

    #[test]
    fn same_content_different_message_makes_distinct_commits() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("file.txt"), "v1").unwrap();
        init(tmp.path()).unwrap();

        fs::write(tmp.path().join("file.txt"), "v2").unwrap();
        apply(tmp.path(), "second").unwrap();
        let after_second = read_head(tmp.path());

        // revert content to v1 (same tree as init) but commit with a new message
        fs::write(tmp.path().join("file.txt"), "v1").unwrap();
        apply(tmp.path(), "back to v1").unwrap();
        let after_revert = read_head(tmp.path());

        // must not collide with the init commit despite identical tree
        assert_ne!(after_second, after_revert);
        let commit_dir = tmp.path().join(".ref/commits").join(&after_revert);
        let msg = fs::read_to_string(commit_dir.join("message")).unwrap();
        assert_eq!(msg, "back to v1");
    }
}
