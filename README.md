# minigit

A minimal, educational reimplementation of Git's core model in Rust. It tracks file changes, stores content-addressed snapshots, records commit history, and lets you travel back to any commit — including nested directory structures.

Built as a learning project to understand how Git works internally.

## How it works

`minigit` stores everything under a `.ref/` directory in your project root:

```
.ref/
├── index                 # current snapshot: "<mode> path:hash" per line
├── HEAD                  # hash of the commit you're currently on
├── objects/              # file contents, named by their SHA-256 hash
│   ├── 2cf24dba...       # content of some file
│   └── abc123...
└── commits/
    └── <commit-hash>/
        ├── tree          # snapshot of the index at commit time
        ├── message       # commit message
        └── parent        # hash of the previous commit (empty for the first)
```

**Content addressing.** Every file's content is hashed with SHA-256. The hash becomes the filename under `objects/`. Two files with identical content share one object — deduplication for free.

**The index** maps each file's path (relative to the repo root, e.g. `src/main.rs`) to its content hash, prefixed with a git-style mode (`100644`, or `100755` for executables — only the executable bit is tracked). `status` compares the working directory against this index to detect changes, in content **or** executable bit.

**Finding the repo.** Commands walk *up* from the current directory to locate the `.ref` root, so `status`/`commit`/`log`/`checkout` work from any subdirectory — just like git finding `.git`. Only `init` acts on the current directory.

**Commit history** is a linked list. Each commit stores its `parent` — the commit that came before it. `HEAD` points at the newest commit. Walking `parent` pointers backward from `HEAD` reconstructs the full history, newest first. A commit's hash is derived from its **tree + parent + message**, so two commits that share a tree (e.g. reverting a file to earlier content) still get distinct identities.

**Deterministic snapshots.** The index is stored sorted by path, so an identical working tree always serializes — and therefore hashes — identically, regardless of the order the filesystem happens to return entries.

**Ignoring paths.** An optional `.refignore` file in the repo root lists paths to skip while scanning (one pattern per line, `#` for comments). A pattern matches a whole relative path or any single path component, so `target` skips the entire `target/` subtree. Patterns support `*`/`?` globs (`*.log`), and a leading `/` anchors to the repo root (`/build` skips only the top-level `build/`, not nested ones). `.ref` is always ignored.

**Durability & safety.** Writes to repository state (index, HEAD, commits) are crash-atomic — written to a temp file and `rename`d into place, so a crash never leaves a half-written file; commits are staged in a temp directory and the whole directory is renamed in. Mutating commands (`commit`, `checkout`) take an exclusive `.ref/lock` so two processes can't corrupt the repo by running at once. Reading an object verifies its content still hashes to its name, catching on-disk corruption.

**Time travel.** `checkout` reads a commit's `tree`, wipes the working directory (except `.ref`), and restores every file from `objects/` by hash — recreating nested directories as needed.

## Commands

| Command | What it does |
|---------|--------------|
| `minigit init` | Initialize a repository: create `.ref/`, snapshot current files, make the first commit |
| `minigit status` | Show files that are Added, Modified, or Deleted since the last commit |
| `minigit commit -m "message"` | Snapshot current state as a new commit |
| `minigit checkout <commit-hash>` | Restore the working directory to a given commit |
| `minigit log` | Show commit history, newest first |
| `minigit gc` | Delete stored objects no longer referenced by the index or any commit |

## Usage

```bash
cargo build

cd your-project
/path/to/minigit init
minigit status
# ...edit files...
minigit status
minigit commit -m "first change"
minigit log
minigit checkout <hash-from-log>
```

## Architecture

The crate is **both a library and a binary**. `src/lib.rs` is the reusable core; `src/main.rs` is a thin CLI shim over it. The library separates the **core** (data model + storage) from the **commands** (user-facing verbs).

| Module | Kind | Responsibility |
|--------|------|----------------|
| `lib.rs` | — | Crate root: module tree + re-exports (`minigit::Repo`, `Index`, `Hash`, `Error`) |
| `main.rs` | binary | Route a parsed command to the library, print output, set the exit code |
| `cli.rs` | core | Argument parsing (pure, no I/O) |
| `error.rs` | core | `Error` enum + `Result` alias; `?`-friendly conversions |
| `hash.rs` | core | `Hash` newtype — the one place SHA-256 is computed |
| `index.rs` | core | `Index` snapshot type: `path:hash` format, parse/serialize, diff |
| `repo.rs` | core | `Repo`: `.ref` layout, object store, worktree walk, commit read/write, restore |
| `init.rs` | command | `init` |
| `status.rs` | command | `status` — diff working tree against the index |
| `commit.rs` | command | `commit` |
| `checkout.rs` | command | `checkout` |
| `log.rs` | command | `log` — history walk |

Dependencies flow one way: commands depend on `Repo`, `Repo` depends on `Index`/`Hash`/`error`. Commands never depend on each other.

### As a library

```rust
use minigit::Repo;

let repo = Repo::init(dir)?;
let working = repo.scan_worktree(true)?;   // hash + store every file
repo.write_index(&working)?;
let hash = repo.write_commit(&working, "snapshot")?;
```

## Testing

Developed test-first. Run the full suite:

```bash
cargo test
```

Four layers of tests, all using temporary directories so nothing touches your real filesystem:

- **Unit tests** (in each module) — each command and core type in isolation, plus nested-directory handling.
- **`cli` parse tests** — the argument grammar, no process spawn.
- **`tests/api.rs`** — the public library API driven the way an external crate would (`minigit::Repo`).
- **`tests/cli.rs`** — the compiled binary end-to-end: stdout, stderr, and exit codes.
- **Doc-tests** — the example in the crate docs is compiled and run.

## Limitations

This is a teaching toy, not a Git replacement:

- **No branches or merges** — history is a single linear chain.
- **Checkout is destructive** — it discards uncommitted files without warning (real Git refuses).
- **No staging area** — `commit` snapshots the entire working directory at once.
- **Flat commit references** — you check out by full hash; there are no tags or short hashes.
- **UTF-8 paths only** — filenames with non-UTF-8 bytes or newlines are rejected (the text index format can't represent them), rather than silently corrupted.
- **Symlinks are not tracked** — they're skipped while scanning (so cyclic links can't cause infinite recursion), rather than recorded as git records them.

## Why "minigit"

A miniature Git — the essential ideas rebuilt from scratch to see the machinery underneath.
