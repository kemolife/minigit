use std::{fs, path::Path};
use sha2::{Sha256, Digest};

pub fn build_index_recursive(root_dir: &Path) -> Result<String, String> {
    let mut index = String::new();
    let ref_dir = root_dir.join(".ref");
    scan(root_dir, root_dir, &ref_dir, &mut index)?;
    fs::write(ref_dir.join("index"), &index).map_err(|e| e.to_string())?;
    Ok(index)
}

// repo_root stays fixed across recursion; current is the dir being scanned now.
fn scan(repo_root: &Path, current: &Path, ref_dir: &Path, index: &mut String) -> Result<(), String> {
    for entry in fs::read_dir(current).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            if path == ref_dir {
                continue;
            }

            scan(repo_root, &path, ref_dir, index)?;
        }

        if path.is_file() {
            let content = fs::read(&path).map_err(|e| e.to_string())?;
            let hash = format!("{:x}", Sha256::digest(&content));

            // copy to objects
            let object_path = ref_dir.join("objects").join(&hash);
            fs::write(&object_path, &content).map_err(|e| e.to_string())?;

            // key = path relative to repo root, e.g. "src/main.rs"
            let rel = path.strip_prefix(repo_root).map_err(|e| e.to_string())?;
            index.push_str(&format!("{}:{}\n", rel.display(), hash));
        }
    }

    Ok(())
}

pub fn write_commit(ref_dir: &Path, index: &str, messag: &str) -> Result<String, String> {
    let hash = format!("{:x}", Sha256::digest(index.as_bytes()));
    let commit_dir = ref_dir.join("commits").join(&hash);
    let head = ref_dir.join("HEAD");
    if !commit_dir.exists() {
        fs::create_dir(&commit_dir).map_err(|e| e.to_string())?;
        fs::write(commit_dir.join("tree"), index).map_err(|e| e.to_string())?;
        fs::write(commit_dir.join("message"), messag).map_err(|e| e.to_string())?;
        
        let head_content = fs::read_to_string(&head).unwrap_or_default();
        fs::write(commit_dir.join("parent"), head_content.trim()).map_err(|e| e.to_string())?;
    }
    //create HEAD
    fs::write(head, &hash).map_err(|e| e.to_string())?;
    Ok(hash)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn scan_finds_root_file() {
        let tmp = tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir(root.join(".ref")).unwrap();
        fs::create_dir(root.join(".ref/objects")).unwrap();
        fs::write(root.join("hello.txt"), "hello").unwrap();

        let mut index = String::new();
        scan(root, root, &root.join(".ref"), &mut index).unwrap();

        assert!(index.lines().any(|l| l.starts_with("hello.txt:")));
    }

    #[test]
    fn scan_finds_nested_file() {
        let tmp = tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir(root.join(".ref")).unwrap();
        fs::create_dir(root.join(".ref/objects")).unwrap();
        fs::create_dir(root.join("src")).unwrap();
        fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();

        let mut index = String::new();
        scan(root, root, &root.join(".ref"), &mut index).unwrap();
        dbg!(&index);

        assert!(index.lines().any(|l| l.starts_with("src/main.rs:")));
    }

    #[test]
    fn scan_skips_ref_dir() {
        let tmp = tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir(root.join(".ref")).unwrap();
        fs::create_dir(root.join(".ref/objects")).unwrap();

        let mut index = String::new();
        scan(root, root, &root.join(".ref"), &mut index).unwrap();

        // nothing from inside .ref leaks into index
        assert!(!index.contains("objects"));
    }
}