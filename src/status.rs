use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::fs;
use sha2::{Sha256, Digest};

#[derive(Debug, PartialEq)]
pub enum FileState {
    Added,
    Modified,
    Deleted,
}

#[derive(Debug)]
pub struct FileStatus {
    pub path: PathBuf,
    pub state: FileState,
}

pub fn status(dir: &Path) -> Result<Vec<FileStatus>, String> {
    let ref_dir = dir.join(".ref");
    if !ref_dir.is_dir() {
        return Err("Not initialized. Run init first.".to_string());
    }

    let mut file_status: Vec<FileStatus> = Vec::new();
    let index = fs::read_to_string(ref_dir.join("index"))
        .map_err(|e| e.to_string())?;
    let mut index_map: HashMap<String, String> = index
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| {
            let (path, hash) = l.split_once(':').unwrap();
            (path.to_string(), hash.to_string())
        }).collect();

    // recursively collect (relative path, hash) of every working file
    let mut current: Vec<(String, String)> = Vec::new();
    collect(dir, dir, &ref_dir, &mut current)?;

    for (name, current_hash) in current {
        match index_map.remove(&name) {
            None => file_status.push(FileStatus { path: PathBuf::from(&name), state: FileState::Added }),
            Some(saved_hash) if saved_hash != current_hash => {
                file_status.push(FileStatus { path: PathBuf::from(&name), state: FileState::Modified })
            }
            Some(_) => {}
        }
    }

    for (name, _) in index_map {
        file_status.push(FileStatus { path: PathBuf::from(name), state: FileState::Deleted });
    }

    Ok(file_status)
}

// walk repo recursively, appending (relative-path, content-hash) for each file
fn collect(repo_root: &Path, current: &Path, ref_dir: &Path, out: &mut Vec<(String, String)>) -> Result<(), String> {
    for entry in fs::read_dir(current).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            if path == *ref_dir {
                continue;
            }
            collect(repo_root, &path, ref_dir, out)?;
        }
        if path.is_file() {
            let content = fs::read(&path).map_err(|e| e.to_string())?;
            let hash = format!("{:x}", Sha256::digest(&content));
            let rel = path.strip_prefix(repo_root).map_err(|e| e.to_string())?;
            out.push((rel.display().to_string(), hash));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::init::init;
    use std::fs;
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
        assert!(result.iter().any(|s| s.path == Path::new("new.txt") && s.state == FileState::Added));
    }

    #[test]
    fn detects_modified_file() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("file.txt"), "original").unwrap();
        init(tmp.path()).unwrap();
        fs::write(tmp.path().join("file.txt"), "modified").unwrap();
        let result = status(tmp.path()).unwrap();
        assert!(result.iter().any(|s| s.path == Path::new("file.txt") && s.state == FileState::Modified));
    }

    #[test]
    fn detects_deleted_file() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("file.txt"), "content").unwrap();
        init(tmp.path()).unwrap();
        fs::remove_file(tmp.path().join("file.txt")).unwrap();
        let result = status(tmp.path()).unwrap();
        assert!(result.iter().any(|s| s.path == Path::new("file.txt") && s.state == FileState::Deleted));
    }

    #[test]
    fn clean_with_nested_file() {
        let tmp = tempdir().unwrap();
        fs::create_dir(tmp.path().join("src")).unwrap();
        fs::write(tmp.path().join("src/main.rs"), "fn main() {}").unwrap();
        init(tmp.path()).unwrap();
        // nested file tracked at init → status sees no change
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
        assert!(result.iter().any(|s| s.path == Path::new("src/main.rs") && s.state == FileState::Modified));
    }

    #[test]
    fn detects_new_nested_file() {
        let tmp = tempdir().unwrap();
        init(tmp.path()).unwrap();
        fs::create_dir(tmp.path().join("src")).unwrap();
        fs::write(tmp.path().join("src/new.rs"), "new").unwrap();
        let result = status(tmp.path()).unwrap();
        assert!(result.iter().any(|s| s.path == Path::new("src/new.rs") && s.state == FileState::Added));
    }
}
