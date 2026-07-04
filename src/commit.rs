use std::path::Path;
use crate::{repo, status};

pub fn apply(dir: &Path, message: &str) -> Result<(), String> {
    let ref_dir = dir.join(".ref");
    if !ref_dir.is_dir() {
        return Err("Not initialized".to_string());
    }

    if status::status(dir)?.is_empty() {
        return Err("Nothing to commit".to_string());
    }

    let index = repo::build_index_recursive(dir)?;
    repo::write_commit(&ref_dir, &index, message)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::init::init;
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
        // index now reflects "changed" — status sees no diff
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
        // new content's hash must appear as an object
        let index = fs::read_to_string(tmp.path().join(".ref/index")).unwrap();
        let hash = index.lines().find_map(|l| l.strip_prefix("file.txt:")).unwrap();
        let object = fs::read_to_string(tmp.path().join(".ref/objects").join(hash)).unwrap();
        assert_eq!(object, "changed");
    }
}