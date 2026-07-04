use std::{fs, path::Path};

pub fn checkout(dir: &Path, hash: &str) -> Result<String, String> {
    let ref_dir = dir.join(".ref");
    if !ref_dir.exists() {
        return Err("Initialize first".to_string());
    }

    let commits_dir = ref_dir.join("commits");
    if !commits_dir.join(hash).exists() {
        return Err(format!("Commit {hash} not found"));
    }

    let head_content = fs::read_to_string(ref_dir.join("HEAD")).map_err(|e| e.to_string())?;
    if head_content.trim() == hash {
        return Err(format!("Already on commit {hash}"));
    }

    let tree = fs::read_to_string(commits_dir.join(hash).join("tree"))
        .map_err(|e| e.to_string())?;

    // wipe working tree (keep .ref), then restore snapshot
    clean_working_dir(dir, &ref_dir)?;

    for line in tree.lines() {
        if line.is_empty() {
            continue;
        }

        let (name, obj_hash) = line.split_once(":").unwrap();
        let content = fs::read(ref_dir.join("objects").join(obj_hash))
            .map_err(|e| e.to_string())?;

        // recreate parent dirs for nested files (e.g. src/main.rs)
        let target = dir.join(name);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(target, content).map_err(|e| e.to_string())?;
    }

    fs::write(ref_dir.join("index"), &tree).map_err(|e| e.to_string())?;
    fs::write(ref_dir.join("HEAD"), hash).map_err(|e| e.to_string())?;

    Ok(hash.to_string())
}

// remove every top-level entry except .ref; remove_dir_all handles nested subtrees
fn clean_working_dir(dir: &Path, ref_dir: &Path) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path == *ref_dir {
            continue;
        }
        if path.is_dir() {
            fs::remove_dir_all(&path).map_err(|e| e.to_string())?;
        } else {
            fs::remove_file(&path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::init::init;
    use crate::commit::apply;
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
        // HEAD moved back
        assert_eq!(head(tmp.path()), first);
        // index matches restored tree — status clean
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
        // nested dir + file recreated with old content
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