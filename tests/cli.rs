//! End-to-end tests driving the compiled `minigit` binary itself — process
//! spawn, stdout/stderr, exit codes, real filesystem. Complements the
//! per-module unit tests, which never exercise argument parsing or exit status.

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::{TempDir, tempdir};

/// A fresh command rooted in `dir` — every call spawns the built binary.
fn minigit(dir: &Path) -> Command {
    let mut cmd = Command::cargo_bin("minigit").unwrap();
    cmd.current_dir(dir);
    cmd
}

/// Run and capture output (for cases that inspect stdout, e.g. reading hashes).
fn run(dir: &Path, args: &[&str]) -> Output {
    minigit(dir).args(args).output().unwrap()
}

/// A repo already initialized in a temp dir. Returns the guard so it lives.
fn init_repo() -> TempDir {
    let tmp = tempdir().unwrap();
    minigit(tmp.path()).arg("init").assert().success();
    tmp
}

#[test]
fn init_reports_success_and_creates_ref() {
    let tmp = tempdir().unwrap();
    minigit(tmp.path())
        .arg("init")
        .assert()
        .success()
        .stdout(predicate::str::contains("Initialized repository"));
    assert!(tmp.path().join(".ref").is_dir());
}

#[test]
fn init_twice_fails_with_nonzero_exit() {
    let tmp = init_repo();
    minigit(tmp.path())
        .arg("init")
        .assert()
        .failure()
        .stderr(predicate::str::contains("already initialized"));
}

#[test]
fn unknown_command_exits_nonzero() {
    let tmp = tempdir().unwrap();
    minigit(tmp.path())
        .arg("frobnicate")
        .assert()
        .failure()
        .stderr(predicate::str::contains("usage: minigit"));
}

#[test]
fn status_without_init_exits_nonzero() {
    let tmp = tempdir().unwrap();
    minigit(tmp.path())
        .arg("status")
        .assert()
        .failure()
        .stderr(predicate::str::contains("not a minigit repository"));
}

#[test]
fn commit_missing_message_exits_nonzero() {
    let tmp = init_repo();
    minigit(tmp.path())
        .args(["commit", "-m"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("usage: commit"));
}

#[test]
fn clean_repo_reports_nothing_changed() {
    let tmp = init_repo();
    minigit(tmp.path())
        .arg("status")
        .assert()
        .success()
        .stdout(predicate::str::contains("Nothing changed"));
}

#[test]
fn status_reports_added_file() {
    let tmp = init_repo();
    std::fs::write(tmp.path().join("new.txt"), "hi").unwrap();
    minigit(tmp.path())
        .arg("status")
        .assert()
        .success()
        .stdout(predicate::str::contains("Added: new.txt"));
}

#[test]
fn commit_without_changes_exits_nonzero() {
    let tmp = init_repo();
    minigit(tmp.path())
        .args(["commit", "-m", "nothing"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("nothing to commit"));
}

#[test]
fn full_lifecycle_init_commit_log_checkout() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();

    // start with a tracked file, then init snapshots it
    std::fs::write(dir.join("a.txt"), "v1").unwrap();
    minigit(dir).arg("init").assert().success();

    // change it and commit
    std::fs::write(dir.join("a.txt"), "v2").unwrap();
    minigit(dir)
        .args(["commit", "-m", "second"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Commited: second"));

    // log shows both commits, newest first
    let out = run(dir, &["log"]);
    assert!(out.status.success());
    let log = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines.len(), 2, "expected two commits, got: {log}");
    assert!(lines[0].contains("second"));
    assert!(lines[1].contains("init commit"));

    // check out the first (init) commit by its hash → content reverts
    let first_hash = lines[1].split_whitespace().next().unwrap();
    minigit(dir)
        .args(["checkout", first_hash])
        .assert()
        .success()
        .stdout(predicate::str::contains("Moved to commit"));
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "v1");
}

#[test]
fn checkout_unknown_hash_exits_nonzero() {
    let tmp = init_repo();
    minigit(tmp.path())
        .args(["checkout", "deadbeef"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not found"));
}

#[test]
fn refignore_excludes_paths_end_to_end() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    std::fs::write(dir.join(".refignore"), "target\n").unwrap();
    minigit(dir).arg("init").assert().success();

    // create an ignored file after init — status must stay clean
    std::fs::create_dir(dir.join("target")).unwrap();
    std::fs::write(dir.join("target/big.o"), "junk").unwrap();
    minigit(dir)
        .arg("status")
        .assert()
        .success()
        .stdout(predicate::str::contains("Nothing changed"));
}

#[test]
fn gc_runs_and_reports() {
    let tmp = init_repo();
    minigit(tmp.path())
        .arg("gc")
        .assert()
        .success()
        .stdout(predicate::str::contains("Removed"));
}

#[test]
fn runs_from_a_subdirectory() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    minigit(dir).arg("init").assert().success();
    std::fs::create_dir_all(dir.join("a/b")).unwrap();

    // status invoked from a/b must discover the repo root and succeed
    minigit(&dir.join("a/b"))
        .arg("status")
        .assert()
        .success()
        .stdout(predicate::str::contains("Nothing changed"));
}
