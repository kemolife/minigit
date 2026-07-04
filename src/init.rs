use std::fs;
use std::path::Path;
use crate::repo;

pub fn init(dir: &Path) -> Result<(), String> {
    let ref_dir = dir.join(".ref");
    if ref_dir.exists() {
        return Err("already initialized".to_string());
    }

    fs::create_dir(&ref_dir).map_err(|e| e.to_string())?;
    fs::create_dir(&ref_dir.join("objects")).map_err(|e| e.to_string())?;
    fs::create_dir(&ref_dir.join("commits")).map_err(|e| e.to_string())?;

    //write index
    let index = repo::build_index_recursive(dir)?;
    //create first commit
    repo::write_commit(&ref_dir, &index, "init commit")?;
    
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn creates_ref_directory() {
        let tmp = tempdir().unwrap();
        init(tmp.path()).unwrap();
        assert!(tmp.path().join(".ref").is_dir());
    }

    #[test]
    fn creates_index_file() {
        let tmp = tempdir().unwrap();
        init(tmp.path()).unwrap();
        assert!(tmp.path().join(".ref/index").exists());
    }

    #[test]
    fn creates_head_file() {
        let tmp = tempdir().unwrap();
        init(tmp.path()).unwrap();
        assert!(tmp.path().join(".ref/HEAD").exists());
    }

    #[test]
    fn head_points_to_existing_commit() {
        let tmp = tempdir().unwrap();
        init(tmp.path()).unwrap();
        let head = fs::read_to_string(tmp.path().join(".ref/HEAD")).unwrap();
        assert!(tmp.path().join(".ref/commits").join(&head).is_dir());
    }

    #[test]
    fn commit_has_tree_and_message() {
        let tmp = tempdir().unwrap();
        init(tmp.path()).unwrap();
        let head = fs::read_to_string(tmp.path().join(".ref/HEAD")).unwrap();
        let commit_dir = tmp.path().join(".ref/commits").join(&head);
        assert!(commit_dir.join("tree").exists());
        assert!(commit_dir.join("message").exists());
    }

    #[test]
    fn tree_matches_index() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("hello.txt"), "hello").unwrap();
        init(tmp.path()).unwrap();
        let head = fs::read_to_string(tmp.path().join(".ref/HEAD")).unwrap();
        let tree = fs::read_to_string(tmp.path().join(".ref/commits").join(&head).join("tree")).unwrap();
        let index = fs::read_to_string(tmp.path().join(".ref/index")).unwrap();
        assert_eq!(tree, index);
    }

    #[test]
    fn copies_content_to_objects() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("hello.txt"), "hello").unwrap();
        init(tmp.path()).unwrap();
        let index = fs::read_to_string(tmp.path().join(".ref/index")).unwrap();
        let hash = index
            .lines()
            .find_map(|l| l.strip_prefix("hello.txt:"))
            .unwrap();
        let object = fs::read_to_string(tmp.path().join(".ref/objects").join(hash)).unwrap();
        assert_eq!(object, "hello");
    }

    #[test]
    fn index_contains_existing_files() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("hello.txt"), "hello").unwrap();
        init(tmp.path()).unwrap();
        let index = fs::read_to_string(tmp.path().join(".ref/index")).unwrap();
        assert!(index.lines().any(|l| l.starts_with("hello.txt:")));
    }

    #[test]
    fn errors_if_already_initialized() {
        let tmp = tempdir().unwrap();
        init(tmp.path()).unwrap();
        assert!(init(tmp.path()).is_err());
    }
}
