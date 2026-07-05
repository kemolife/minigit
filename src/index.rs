use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::hash::Hash;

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

/// One tracked file: its content hash plus whether it is executable. Like git,
/// only the executable bit is tracked — not full permissions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub hash: Hash,
    pub executable: bool,
}

/// A snapshot mapping each repo-relative path to its [`Entry`].
///
/// Owns the on-disk line format — `<mode> <path>:<hash>`, git-style mode
/// (`100644`/`100755`) — and the diff semantics that `status` reports. Backed
/// by a `BTreeMap` so serialization is sorted and therefore deterministic: the
/// tree hash does not depend on `read_dir` ordering.
#[derive(Debug, Default, Clone)]
pub struct Index {
    entries: BTreeMap<String, Entry>,
}

impl Index {
    pub fn new() -> Self {
        Index::default()
    }

    pub fn insert(&mut self, path: String, entry: Entry) {
        self.entries.insert(path, entry);
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &Entry)> {
        self.entries.iter()
    }

    /// Parse the line format `<mode> <path>:<hash>`. The hash is hex (never
    /// contains a colon), so split it off the *last* colon — paths may legally
    /// contain ':'. Blank or malformed lines are skipped rather than panicking.
    pub fn parse(text: &str) -> Self {
        let mut entries = BTreeMap::new();
        for line in text.lines() {
            let line = line.trim_end();
            if line.is_empty() {
                continue;
            }
            let Some((mode, rest)) = line.split_once(' ') else {
                continue;
            };
            let Some((path, hash)) = rest.rsplit_once(':') else {
                continue;
            };
            entries.insert(
                path.to_string(),
                Entry {
                    hash: Hash::from_hex(hash),
                    executable: mode == "100755",
                },
            );
        }
        Index { entries }
    }

    /// Serialize back to the line format, sorted by path (BTreeMap order).
    pub fn serialize(&self) -> String {
        let mut out = String::new();
        for (path, entry) in &self.entries {
            let mode = if entry.executable { "100755" } else { "100644" };
            out.push_str(mode);
            out.push(' ');
            out.push_str(path);
            out.push(':');
            out.push_str(entry.hash.as_str());
            out.push('\n');
        }
        out
    }

    /// Diff a saved snapshot (`self`) against the current `working` snapshot.
    /// A file counts as `Modified` if its content **or** its executable bit
    /// changed (`Entry` compares both).
    pub fn diff(&self, working: &Index) -> Vec<FileStatus> {
        let mut out = Vec::new();

        for (path, working_entry) in &working.entries {
            match self.entries.get(path) {
                None => out.push(FileStatus {
                    path: PathBuf::from(path),
                    state: FileState::Added,
                }),
                Some(saved_entry) if saved_entry != working_entry => out.push(FileStatus {
                    path: PathBuf::from(path),
                    state: FileState::Modified,
                }),
                Some(_) => {}
            }
        }

        for path in self.entries.keys() {
            if !working.entries.contains_key(path) {
                out.push(FileStatus {
                    path: PathBuf::from(path),
                    state: FileState::Deleted,
                });
            }
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn entry(content: &str, executable: bool) -> Entry {
        Entry {
            hash: Hash::of(content.as_bytes()),
            executable,
        }
    }

    fn idx(pairs: &[(&str, &str)]) -> Index {
        let mut i = Index::new();
        for (p, c) in pairs {
            i.insert(p.to_string(), entry(c, false));
        }
        i
    }

    #[test]
    fn serialize_is_sorted_and_deterministic() {
        let a = idx(&[("b.txt", "1"), ("a.txt", "2")]);
        let b = idx(&[("a.txt", "2"), ("b.txt", "1")]);
        // insertion order differs, serialization must not
        assert_eq!(a.serialize(), b.serialize());
        assert!(a.serialize().starts_with("100644 a.txt:"));
    }

    #[test]
    fn parse_roundtrips() {
        let original = idx(&[("src/main.rs", "x"), ("a", "y")]);
        let parsed = Index::parse(&original.serialize());
        assert_eq!(parsed.serialize(), original.serialize());
    }

    #[test]
    fn executable_bit_roundtrips() {
        let mut i = Index::new();
        i.insert("run.sh".to_string(), entry("x", true));
        let text = i.serialize();
        assert!(text.starts_with("100755 run.sh:"));
        let (_, e) = Index::parse(&text)
            .iter()
            .next()
            .map(|(p, e)| (p.clone(), e.clone()))
            .unwrap();
        assert!(e.executable);
    }

    #[test]
    fn parse_handles_path_with_spaces() {
        // mode splits on the FIRST space; the path keeps the rest
        let parsed = Index::parse("100644 resd sdd.sd:abc123\n");
        let (path, entry) = parsed.iter().next().unwrap();
        assert_eq!(path, "resd sdd.sd");
        assert_eq!(entry.hash.as_str(), "abc123");
        // and it must round-trip
        assert_eq!(parsed.serialize(), "100644 resd sdd.sd:abc123\n");
    }

    #[test]
    fn parse_handles_path_with_colon() {
        // hash is the final colon-delimited field; the path keeps its colon
        let parsed = Index::parse("100644 weird:name.txt:abc123\n");
        let (path, entry) = parsed.iter().next().unwrap();
        assert_eq!(path, "weird:name.txt");
        assert_eq!(entry.hash.as_str(), "abc123");
    }

    #[test]
    fn parse_skips_malformed_lines() {
        // lines missing the mode-space or the hash-colon must be ignored, not panic
        let parsed = Index::parse("garbage-no-space\n100644 ok:hash\n");
        assert_eq!(parsed.iter().count(), 1);
    }

    #[test]
    fn diff_reports_added_modified_deleted() {
        let saved = idx(&[("keep", "v1"), ("change", "v1"), ("gone", "v1")]);
        let working = idx(&[("keep", "v1"), ("change", "v2"), ("new", "v1")]);
        let d = saved.diff(&working);

        let state = |name: &str| {
            d.iter()
                .find(|s| s.path == Path::new(name))
                .map(|s| &s.state)
        };
        assert_eq!(state("new"), Some(&FileState::Added));
        assert_eq!(state("change"), Some(&FileState::Modified));
        assert_eq!(state("gone"), Some(&FileState::Deleted));
        assert_eq!(state("keep"), None);
    }

    #[test]
    fn diff_detects_mode_change() {
        let mut saved = Index::new();
        saved.insert("run.sh".to_string(), entry("same", false));
        let mut working = Index::new();
        working.insert("run.sh".to_string(), entry("same", true)); // same content, now +x
        let d = saved.diff(&working);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].state, FileState::Modified);
    }
}
