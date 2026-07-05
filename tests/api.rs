//! Library-consumer tests: drive the public API directly, no subprocess.
//! This is the payoff of the lib/bin split — core logic is exercised as
//! `minigit::Repo` the way an external crate would use it.

use minigit::{FileState, Repo};
use tempfile::tempdir;

#[test]
fn init_commit_checkout_via_public_api() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();

    std::fs::write(dir.join("a.txt"), "v1").unwrap();
    let repo = Repo::init(dir).unwrap();
    let first = repo.head().unwrap();

    // make a second commit through the API
    std::fs::write(dir.join("a.txt"), "v2").unwrap();
    let working = repo.scan_worktree(true).unwrap();
    repo.write_index(&working).unwrap();
    let second = repo.write_commit(&working, "second").unwrap();

    assert_ne!(first, second);
    assert_eq!(repo.read_commit(&second).unwrap().message, "second");

    // restore the first snapshot
    let first_tree = repo.read_commit(&first).unwrap().tree;
    repo.restore(&first_tree).unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "v1");
}

#[test]
fn diff_reports_changes_through_index() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    std::fs::write(dir.join("a.txt"), "v1").unwrap();
    let repo = Repo::init(dir).unwrap();

    std::fs::write(dir.join("a.txt"), "v2").unwrap();
    std::fs::write(dir.join("b.txt"), "new").unwrap();

    let saved = repo.read_index().unwrap();
    let working = repo.scan_worktree(false).unwrap();
    let changes = saved.diff(&working);

    let state = |name: &str| {
        changes
            .iter()
            .find(|s| s.path == std::path::Path::new(name))
            .map(|s| &s.state)
    };
    assert_eq!(state("a.txt"), Some(&FileState::Modified));
    assert_eq!(state("b.txt"), Some(&FileState::Added));
}
