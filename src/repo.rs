use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::hash::Hash;
use crate::index::{Entry, Index};

/// A commit read back from disk: the tree it snapshots, its message, and the
/// hash of its parent ("" for the very first commit).
pub struct Commit {
    pub tree: Index,
    pub message: String,
    pub parent: String,
}

/// The repository: owner of the `.ref` on-disk layout, the content-addressed
/// object store, commit reading/writing, and the single worktree walker.
///
/// Every path under `.ref` is derived here and nowhere else, so the store
/// layout, the hashing rule, and the "not initialized" guard each live in one
/// place.
pub struct Repo {
    root: PathBuf,
}

impl Repo {
    /// Open an existing repository rooted exactly at `root`.
    pub fn open(root: &Path) -> Result<Self> {
        let repo = Repo {
            root: root.to_path_buf(),
        };
        if !repo.ref_dir().is_dir() {
            return Err(Error::NotInitialized);
        }
        Ok(repo)
    }

    /// Locate the repository by walking up from `start` until a `.ref`
    /// directory is found — so commands work from any subdirectory, not just
    /// the root (like git finding `.git`).
    pub fn discover(start: &Path) -> Result<Self> {
        let mut dir = start.canonicalize()?;
        loop {
            if dir.join(".ref").is_dir() {
                return Ok(Repo { root: dir });
            }
            match dir.parent() {
                Some(parent) => dir = parent.to_path_buf(),
                None => return Err(Error::NotInitialized),
            }
        }
    }

    /// Create a fresh repository, snapshot the worktree, make the first commit.
    pub fn init(root: &Path) -> Result<Self> {
        let repo = Repo {
            root: root.to_path_buf(),
        };
        if repo.ref_dir().exists() {
            return Err(Error::AlreadyInitialized);
        }
        fs::create_dir(repo.ref_dir())?;
        fs::create_dir(repo.objects_dir())?;
        fs::create_dir(repo.commits_dir())?;

        let index = repo.scan_worktree(true)?;
        repo.write_index(&index)?;
        repo.write_commit(&index, "init commit")?;
        Ok(repo)
    }

    // ---- layout (the only place `.ref` structure is spelled out) ----

    fn ref_dir(&self) -> PathBuf {
        self.root.join(".ref")
    }
    fn objects_dir(&self) -> PathBuf {
        self.ref_dir().join("objects")
    }
    fn commits_dir(&self) -> PathBuf {
        self.ref_dir().join("commits")
    }
    fn head_path(&self) -> PathBuf {
        self.ref_dir().join("HEAD")
    }
    fn index_path(&self) -> PathBuf {
        self.ref_dir().join("index")
    }
    fn ignore_path(&self) -> PathBuf {
        self.root.join(".refignore")
    }

    // ---- object store ----

    /// Store content under its own hash. Idempotent: same content, same object.
    pub fn store_object(&self, content: &[u8]) -> Result<Hash> {
        let hash = Hash::of(content);
        write_atomic(&self.objects_dir().join(hash.as_str()), content)?;
        Ok(hash)
    }

    pub fn load_object(&self, hash: &Hash) -> Result<Vec<u8>> {
        Ok(fs::read(self.objects_dir().join(hash.as_str()))?)
    }

    // ---- HEAD ----

    /// The current commit hash, trimmed. "" if HEAD is missing (pre-first-commit).
    pub fn head(&self) -> Result<String> {
        Ok(fs::read_to_string(self.head_path())?.trim().to_string())
    }

    pub fn set_head(&self, hash: &str) -> Result<()> {
        write_atomic(&self.head_path(), hash.as_bytes())?;
        Ok(())
    }

    // ---- index ----

    pub fn read_index(&self) -> Result<Index> {
        Ok(Index::parse(&fs::read_to_string(self.index_path())?))
    }

    pub fn write_index(&self, index: &Index) -> Result<()> {
        write_atomic(&self.index_path(), index.serialize().as_bytes())?;
        Ok(())
    }

    // ---- ignore ----

    /// Patterns to skip while walking. `.ref` is always ignored; the rest come
    /// from an optional `.refignore` file (one pattern per line, `#` comments).
    fn load_ignore(&self) -> Vec<String> {
        let mut patterns = vec![".ref".to_string()];
        if let Ok(text) = fs::read_to_string(self.ignore_path()) {
            for line in text.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                patterns.push(line.trim_end_matches('/').to_string());
            }
        }
        patterns
    }

    // ---- worktree walk (single walker, shared by status/commit/init) ----

    /// Build an [`Index`] of the working tree. When `store` is true, each file's
    /// content is also written into the object store during the same pass —
    /// so a commit reads and hashes every file exactly once.
    pub fn scan_worktree(&self, store: bool) -> Result<Index> {
        let ignore = self.load_ignore();
        let mut index = Index::new();
        let root = self.root.clone();
        self.walk(&root, &ignore, store, &mut index)?;
        Ok(index)
    }

    fn walk(
        &self,
        current: &Path,
        ignore: &[String],
        store: bool,
        index: &mut Index,
    ) -> Result<()> {
        for entry in fs::read_dir(current)? {
            let entry = entry?;
            let path = entry.path();
            let rel = path.strip_prefix(&self.root)?;
            if is_ignored(rel, ignore) {
                continue;
            }
            // Classify WITHOUT following symlinks: `DirEntry::file_type` is a
            // no-follow stat. A symlink to a parent would otherwise recurse
            // forever (stack overflow), and a symlink to a file would be stored
            // as its target's content. Symlinks are simply not tracked.
            let file_type = entry.file_type()?;
            if file_type.is_symlink() {
                continue;
            } else if file_type.is_dir() {
                self.walk(&path, ignore, store, index)?;
            } else if file_type.is_file() {
                let content = fs::read(&path)?;
                let hash = if store {
                    self.store_object(&content)?
                } else {
                    Hash::of(&content)
                };
                let key = rel
                    .to_str()
                    .ok_or_else(|| Error::Path(format!("non-UTF-8 path unsupported: {}", rel.display())))?;
                if key.contains('\n') {
                    return Err(Error::Path(format!("path contains newline, unsupported: {key}")));
                }
                index.insert(
                    key.to_string(),
                    Entry {
                        hash,
                        executable: is_executable(&path)?,
                    },
                );
            }
        }
        Ok(())
    }

    // ---- commits ----

    /// Write a commit. Its identity hashes tree **+ parent + message**, so two
    /// commits that share a tree but differ in message or history get distinct
    /// hashes (fixes the tree-only collision). HEAD moves to the new commit.
    pub fn write_commit(&self, tree: &Index, message: &str) -> Result<String> {
        let tree_str = tree.serialize();
        let parent = self.head().unwrap_or_default();
        let payload = format!("{tree_str}\0{parent}\0{message}");
        let hash = Hash::of(payload.as_bytes()).as_str().to_string();

        let commit_dir = self.commits_dir().join(&hash);
        if !commit_dir.exists() {
            fs::create_dir(&commit_dir)?;
            write_atomic(&commit_dir.join("tree"), tree_str.as_bytes())?;
            write_atomic(&commit_dir.join("message"), message.as_bytes())?;
            write_atomic(&commit_dir.join("parent"), parent.as_bytes())?;
        }
        self.set_head(&hash)?;
        Ok(hash)
    }

    pub fn read_commit(&self, hash: &str) -> Result<Commit> {
        let commit_dir = self.commits_dir().join(hash);
        if !commit_dir.exists() {
            return Err(Error::CommitNotFound(hash.to_string()));
        }
        let tree = Index::parse(&fs::read_to_string(commit_dir.join("tree"))?);
        let message = fs::read_to_string(commit_dir.join("message"))?;
        let parent = fs::read_to_string(commit_dir.join("parent"))
            .unwrap_or_default()
            .trim()
            .to_string();
        Ok(Commit {
            tree,
            message,
            parent,
        })
    }

    pub fn commit_exists(&self, hash: &str) -> bool {
        self.commits_dir().join(hash).exists()
    }

    // ---- checkout ----

    /// Replace the working tree with a snapshot: wipe everything but `.ref`,
    /// restore each tracked file from the object store, and re-point the index.
    pub fn restore(&self, tree: &Index) -> Result<()> {
        self.clean_working_dir()?;
        for (name, entry) in tree.iter() {
            let content = self.load_object(&entry.hash)?;
            let target = self.root.join(name);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&target, content)?;
            set_executable(&target, entry.executable)?;
        }
        self.write_index(tree)?;
        Ok(())
    }

    fn clean_working_dir(&self) -> Result<()> {
        let ref_dir = self.ref_dir();
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            let path = entry.path();
            if path == ref_dir {
                continue;
            }
            // No-follow: `file_type().is_dir()` is false for a symlink-to-dir,
            // so we `remove_file` (unlink the link) instead of `remove_dir_all`
            // recursing through it and deleting files outside the repo.
            if entry.file_type()?.is_dir() {
                fs::remove_dir_all(&path)?;
            } else {
                fs::remove_file(&path)?;
            }
        }
        Ok(())
    }
}

/// Whether a file carries any executable bit. Unix-only; always false
/// elsewhere (the mode concept does not exist there).
#[cfg(unix)]
fn is_executable(path: &Path) -> Result<bool> {
    use std::os::unix::fs::PermissionsExt;
    Ok(fs::metadata(path)?.permissions().mode() & 0o111 != 0)
}
#[cfg(not(unix))]
fn is_executable(_path: &Path) -> Result<bool> {
    Ok(false)
}

/// Apply the tracked executable bit to a just-restored file. Normalized like
/// git: `0o755` if executable, else `0o644`. No-op on non-Unix.
#[cfg(unix)]
fn set_executable(path: &Path, executable: bool) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = if executable { 0o755 } else { 0o644 };
    fs::set_permissions(path, fs::Permissions::from_mode(mode))?;
    Ok(())
}
#[cfg(not(unix))]
fn set_executable(_path: &Path, _executable: bool) -> Result<()> {
    Ok(())
}

/// A path is ignored if its full relative form matches a pattern, or any of its
/// components does (so `target` skips the whole `target/` subtree).
fn is_ignored(rel: &Path, patterns: &[String]) -> bool {
    let rel_str = rel.to_string_lossy();
    patterns.iter().any(|p| {
        rel_str == p.as_str()
            || rel
                .components()
                .any(|c| c.as_os_str().to_string_lossy() == *p)
    })
}

/// Write `bytes` to `path` crash-atomically: fill a sibling temp file, fsync
/// it, then rename it over the target. `rename` is atomic on the same
/// filesystem, so a crash leaves either the old file or the new one — never a
/// half-written one.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;

    // Append ".tmp" to the full name (not `with_extension`, which would REPLACE
    // a real extension — `a.txt` → `a.tmp` — and could clobber a tracked file).
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn object_store_roundtrips() {
        let tmp = tempdir().unwrap();
        let repo = Repo::init(tmp.path()).unwrap();
        let hash = repo.store_object(b"payload").unwrap();
        assert_eq!(repo.load_object(&hash).unwrap(), b"payload");
    }

    #[test]
    fn open_errors_without_ref_dir() {
        let tmp = tempdir().unwrap();
        assert!(Repo::open(tmp.path()).is_err());
    }

    #[test]
    fn scan_finds_root_and_nested_files() {
        let tmp = tempdir().unwrap();
        fs::create_dir(tmp.path().join("src")).unwrap();
        fs::write(tmp.path().join("hello.txt"), "hello").unwrap();
        fs::write(tmp.path().join("src/main.rs"), "fn main() {}").unwrap();
        let repo = Repo::init(tmp.path()).unwrap();

        let index = repo.scan_worktree(false).unwrap();
        let serialized = index.serialize();
        assert!(serialized.contains("hello.txt:"));
        assert!(serialized.contains("src/main.rs:"));
    }

    #[test]
    fn scan_skips_ref_dir() {
        let tmp = tempdir().unwrap();
        let repo = Repo::init(tmp.path()).unwrap();
        let index = repo.scan_worktree(false).unwrap();
        assert!(!index.serialize().contains(".ref"));
    }

    #[test]
    fn refignore_excludes_matching_paths() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("keep.txt"), "k").unwrap();
        fs::create_dir(tmp.path().join("build")).unwrap();
        fs::write(tmp.path().join("build/artifact.o"), "junk").unwrap();
        fs::write(tmp.path().join(".refignore"), "build\n# a comment\n").unwrap();
        let repo = Repo::init(tmp.path()).unwrap();

        let serialized = repo.scan_worktree(false).unwrap().serialize();
        assert!(serialized.contains("keep.txt:"));
        assert!(!serialized.contains("artifact.o"));
    }

    #[test]
    fn commit_hash_depends_on_message() {
        let tmp = tempdir().unwrap();
        let repo = Repo::init(tmp.path()).unwrap();
        let tree = repo.read_index().unwrap();
        // same tree, two different messages → two distinct commits (B1)
        let a = repo.write_commit(&tree, "message one").unwrap();
        let b = repo.write_commit(&tree, "message two").unwrap();
        assert_ne!(a, b);
        assert_eq!(repo.read_commit(&b).unwrap().message, "message two");
    }

    #[test]
    fn discover_finds_root_from_nested_subdir() {
        let tmp = tempdir().unwrap();
        Repo::init(tmp.path()).unwrap();
        fs::create_dir_all(tmp.path().join("a/b")).unwrap();

        // walking up from a/b must land on the repo root
        let repo = Repo::discover(&tmp.path().join("a/b")).unwrap();
        assert!(!repo.head().unwrap().is_empty());
    }

    #[test]
    fn discover_errors_outside_any_repo() {
        let tmp = tempdir().unwrap();
        assert!(Repo::discover(tmp.path()).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn skips_symlinks_and_survives_cycles() {
        use std::os::unix::fs::symlink;
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        fs::write(dir.join("real.txt"), "x").unwrap();
        fs::create_dir(dir.join("sub")).unwrap();
        // cyclic symlink: sub/loop -> repo root (would recurse forever if followed)
        symlink(dir, dir.join("sub/loop")).unwrap();
        // symlink to a file
        symlink(dir.join("real.txt"), dir.join("link.txt")).unwrap();

        // must complete, not stack-overflow
        let repo = Repo::init(dir).unwrap();
        let index = repo.read_index().unwrap();
        let names: Vec<String> = index.iter().map(|(p, _)| p.clone()).collect();

        assert!(names.iter().any(|p| p == "real.txt"));
        assert!(!names.iter().any(|p| p.contains("loop"))); // cycle not entered
        assert!(!names.iter().any(|p| p == "link.txt")); // symlink not tracked
    }

    #[cfg(unix)]
    #[test]
    fn tracks_and_restores_executable_bit() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        fs::write(dir.join("run.sh"), "#!/bin/sh\n").unwrap();
        fs::set_permissions(dir.join("run.sh"), fs::Permissions::from_mode(0o755)).unwrap();

        let repo = Repo::init(dir).unwrap();

        // the index recorded it as executable
        let index = repo.read_index().unwrap();
        let (_, entry) = index.iter().find(|(p, _)| p.as_str() == "run.sh").unwrap();
        assert!(entry.executable);

        // strip the bit, then restoring the snapshot puts it back
        fs::set_permissions(dir.join("run.sh"), fs::Permissions::from_mode(0o644)).unwrap();
        let tree = repo.read_commit(&repo.head().unwrap()).unwrap().tree;
        repo.restore(&tree).unwrap();

        let mode = fs::metadata(dir.join("run.sh")).unwrap().permissions().mode();
        assert!(mode & 0o111 != 0, "executable bit was not restored");
    }
}
