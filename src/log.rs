use std::{path::Path, fs};


pub fn log(dir: &Path) -> Result<String, String> {
    let ref_dir = dir.join(".ref");
    if !ref_dir.exists() {
        return Err("Initialize first".to_string())
    }
    let mut log = String::new();
    let mut commit = fs::read_to_string(ref_dir.join("HEAD"))
        .map_err(|e| e.to_string())?
        .trim()
        .to_string();
    let commits_dir = ref_dir.join("commits");
    while !commit.is_empty() {
        let commit_dir = commits_dir.join(&commit);
        let message = fs::read_to_string(commit_dir.join("message"))
            .map_err(|e| e.to_string())?;
        log.push_str(&format!("{} {}\n", commit, message));

        commit = fs::read_to_string(commit_dir.join("parent"))
            .unwrap_or_default()
            .trim()
            .to_string();
    }

    Ok(log)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::init::init;
    use crate::commit::apply;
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
        // all three present
        assert!(out.contains("init commit"));
        assert!(out.contains("second"));
        assert!(out.contains("third"));
        // newest first: third before second before first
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