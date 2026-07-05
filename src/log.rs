use std::path::Path;

use crate::error::Result;
use crate::repo::Repo;

pub fn log(dir: &Path) -> Result<String> {
    let repo = Repo::discover(dir)?;
    let mut out = String::new();
    let mut hash = repo.head()?;

    // walk parent pointers back from HEAD, newest first
    while !hash.is_empty() {
        let commit = repo.read_commit(&hash)?;
        out.push_str(&format!("{} {}\n", hash, commit.message));
        hash = commit.parent;
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commit::apply;
    use crate::init::init;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn errors_when_not_initialized() {
        let tmp = tempdir().unwrap();
        assert!(log(tmp.path()).is_err());
    }

    #[test]
    fn shows_first_commit_after_init() {
        let tmp = tempdir().unwrap();
        init(tmp.path()).unwrap();
        let out = log(tmp.path()).unwrap();
        assert!(out.contains("init commit"));
    }

    #[test]
    fn shows_all_commits_newest_first() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("file.txt"), "v1").unwrap();
        init(tmp.path()).unwrap();
        fs::write(tmp.path().join("file.txt"), "v2").unwrap();
        apply(tmp.path(), "second").unwrap();
        fs::write(tmp.path().join("file.txt"), "v3").unwrap();
        apply(tmp.path(), "third").unwrap();

        let out = log(tmp.path()).unwrap();
        assert!(out.contains("init commit"));
        assert!(out.contains("second"));
        assert!(out.contains("third"));
        let third = out.find("third").unwrap();
        let second = out.find("second").unwrap();
        let first = out.find("init commit").unwrap();
        assert!(third < second && second < first);
    }

    #[test]
    fn one_line_per_commit() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("file.txt"), "v1").unwrap();
        init(tmp.path()).unwrap();
        fs::write(tmp.path().join("file.txt"), "v2").unwrap();
        apply(tmp.path(), "second").unwrap();

        let out = log(tmp.path()).unwrap();
        assert_eq!(out.lines().count(), 2);
    }
}
