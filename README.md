# minigit

A minimal, educational reimplementation of Git's core model in Rust. It tracks file changes, stores content-addressed snapshots, records commit history, and lets you travel back to any commit — including nested directory structures.

Built as a learning project to understand how Git works internally.

## How it works

`minigit` stores everything under a `.ref/` directory in your project root:

```
.ref/
├── index                 # current snapshot: "path:hash" per line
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

**The index** maps each file's path (relative to the repo root, e.g. `src/main.rs`) to its content hash. `status` compares the working directory against this index to detect changes.

**Commit history** is a linked list. Each commit stores its `parent` — the commit that came before it. `HEAD` points at the newest commit. Walking `parent` pointers backward from `HEAD` reconstructs the full history, newest first.

**Time travel.** `checkout` reads a commit's `tree`, wipes the working directory (except `.ref`), and restores every file from `objects/` by hash — recreating nested directories as needed.

## Commands

| Command | What it does |
|---------|--------------|
| `minigit init` | Initialize a repository: create `.ref/`, snapshot current files, make the first commit |
| `minigit status` | Show files that are Added, Modified, or Deleted since the last commit |
| `minigit commit -m "message"` | Snapshot current state as a new commit |
| `minigit checkout <commit-hash>` | Restore the working directory to a given commit |
| `minigit log` | Show commit history, newest first |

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

The code separates **commands** (user-facing verbs) from the shared **core**:

| Module | Responsibility |
|--------|----------------|
| `main.rs` | Parse arguments, route to commands |
| `repo.rs` | Core: recursive file scanning, object storage, commit writing (shared by all commands) |
| `init.rs` | `init` command |
| `status.rs` | `status` command + change detection |
| `commit.rs` | `commit` command |
| `checkout.rs` | `checkout` command + working-directory restore |
| `log.rs` | `log` command + history walk |

Dependencies flow one way: commands depend on the core, never on each other.

## Testing

Developed test-first. Run the full suite:

```bash
cargo test
```

Tests cover each command in isolation, plus nested-directory handling, using temporary directories so nothing touches your real filesystem.

## Limitations

This is a teaching toy, not a Git replacement:

- **No branches or merges** — history is a single linear chain.
- **Checkout is destructive** — it discards uncommitted files without warning (real Git refuses).
- **No staging area** — `commit` snapshots the entire working directory at once.
- **Flat commit references** — you check out by full hash; there are no tags or short hashes.

## Why "minigit"

A miniature Git — the essential ideas rebuilt from scratch to see the machinery underneath.
