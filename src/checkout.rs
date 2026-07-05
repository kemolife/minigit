use std::path::Path;

use crate::error::{Error, Result};
use crate::repo::Repo;

pub fn checkout(dir: &Path, hash: &str) -> Result<String> {
    let repo = Repo::discover(dir)?;
    let _lock = repo.lock()?; // block concurrent mutators; released on return

    if !repo.commit_exists(hash) {
        return Err(Error::CommitNotFound(hash.to_string()));
    }
    if repo.head()? == hash {
        return Err(Error::AlreadyOnCommit(hash.to_string()));
    }

    let commit = repo.read_commit(hash)?;
    repo.restore(&commit.tree)?;
    repo.set_head(hash)?;

    Ok(hash.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commit::apply;
    use crate::init::init;
    use std::fs;
    use tempfile::tempdir;

    fn head(dir: &Path) -> String {
        fs::read_to_string(dir.join(".ref/HEAD")).unwrap()
    }

    #[test]
    fn errors_when_not_initialized() {
        let tmp = tempdir().unwrap();
        assert!(checkout(tmp.path(), "abc").is_err());
    }

    #[test]
    fn errors_when_commit_not_found() {
        let tmp = tempdir().unwrap();
        init(tmp.path()).unwrap();
        assert!(checkout(tmp.path(), "nonexistent").is_err());
    }

    #[test]
    fn errors_when_already_on_commit() {
        let tmp = tempdir().unwrap();
        init(tmp.path()).unwrap();
        let current = head(tmp.path());
        assert!(checkout(tmp.path(), &current).is_err());
    }

    #[test]
    fn restores_old_content() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("file.txt"), "v1").unwrap();
        init(tmp.path()).unwrap();
        let first = head(tmp.path());

        fs::write(tmp.path().join("file.txt"), "v2").unwrap();
        apply(tmp.path(), "second").unwrap();

        checkout(tmp.path(), &first).unwrap();
        let restored = fs::read_to_string(tmp.path().join("file.txt")).unwrap();
        assert_eq!(restored, "v1");
    }

    #[test]
    fn removes_files_added_after_commit() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("file.txt"), "v1").unwrap();
        init(tmp.path()).unwrap();
        let first = head(tmp.path());

        fs::write(tmp.path().join("new.txt"), "new").unwrap();
        apply(tmp.path(), "add new").unwrap();

        checkout(tmp.path(), &first).unwrap();
        assert!(!tmp.path().join("new.txt").exists());
    }

    #[test]
    fn moves_head_and_index() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("file.txt"), "v1").unwrap();
        init(tmp.path()).unwrap();
        let first = head(tmp.path());

        fs::write(tmp.path().join("file.txt"), "v2").unwrap();
        apply(tmp.path(), "second").unwrap();

        checkout(tmp.path(), &first).unwrap();
        assert_eq!(head(tmp.path()), first);
        assert!(crate::status::status(tmp.path()).unwrap().is_empty());
    }

    #[test]
    fn does_not_delete_ref_dir() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("file.txt"), "v1").unwrap();
        init(tmp.path()).unwrap();
        let first = head(tmp.path());

        fs::write(tmp.path().join("file.txt"), "v2").unwrap();
        apply(tmp.path(), "second").unwrap();

        checkout(tmp.path(), &first).unwrap();
        assert!(tmp.path().join(".ref").is_dir());
        assert!(tmp.path().join(".ref/commits").is_dir());
    }

    #[test]
    fn restores_nested_file() {
        let tmp = tempdir().unwrap();
        fs::create_dir(tmp.path().join("src")).unwrap();
        fs::write(tmp.path().join("src/main.rs"), "v1").unwrap();
        init(tmp.path()).unwrap();
        let first = head(tmp.path());

        fs::write(tmp.path().join("src/main.rs"), "v2").unwrap();
        apply(tmp.path(), "second").unwrap();

        checkout(tmp.path(), &first).unwrap();
        let restored = fs::read_to_string(tmp.path().join("src/main.rs")).unwrap();
        assert_eq!(restored, "v1");
    }

    #[test]
    fn removes_nested_file_added_after_commit() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("root.txt"), "r").unwrap();
        init(tmp.path()).unwrap();
        let first = head(tmp.path());

        fs::create_dir(tmp.path().join("src")).unwrap();
        fs::write(tmp.path().join("src/new.rs"), "new").unwrap();
        apply(tmp.path(), "add nested").unwrap();

        checkout(tmp.path(), &first).unwrap();
        assert!(!tmp.path().join("src/new.rs").exists());
    }
}
