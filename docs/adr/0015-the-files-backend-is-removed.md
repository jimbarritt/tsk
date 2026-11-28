# 15. The files backend is removed

Date: 2026-10-18

## Status

Accepted. It removes the git-file ledger that ADR 0014 kept as a second implementation of
the `LedgerStore` trait. ADR 0014 otherwise applies: Dolt is the ledger store, it runs as
an external binary, and git is the transport.

## Context

- tsk is committed to Dolt (ADR 0014), so the files backend is no longer required.
- Every feature since the Dolt schema work was built twice, once for each backend, with a
  conformance case for each. Several trait methods name mechanism of the files store, such
  as `pending_inspect_hint`.

Every release up to and including v0.15.1 contains the files backend and is tagged. A user
who needs a file ledger can build or install that release.

## Options considered

| Option | What it is | Finding |
|---|---|---|
| A. Keep it first class | Every feature ships on both backends | Pays the parity cost per task for an unused backend |
| B. Freeze it as a reference | New features may skip it | Two behaviours behind one trait; no shared conformance cases |
| C. Remove it | Delete the store and everything only it used | The tags keep the code. The seam stays as a trait with one implementation |

## Decision

1. **The files backend is removed in 0.16.0.** The store (`store/files.rs`), `tsk ledger
   migrate-to-dolt`, the `[ledger] backend` setting and `TSK_LEDGER_BACKEND`, and the
   parts of `fetch.rs` and `push.rs` that only it used are deleted.
2. **Release v0.15.1 is the last release that has the files backend.**
3. **The `LedgerStore` trait stays.** It has one implementation, `DoltStore`, and
   the command modules still access the ledger only through it. Trait methods that only the
   files store needed are deleted.
4. **The conformance suite runs each case once.** The cases check behaviour of the Dolt
   ledger. The `git` parameterisation and the cases that only the files store could run
   are deleted. A conformance case checks that a ledger stored in a nexus repo
   (`ledgers/<id>/ledger` and `ledgers/<id>/docs`) round-trips between two clones, which was the
   one thing the files backend did for nexus ledgers that needed an explicit check.
5. **The worktree machinery stays where Dolt uses it.** The compare-and-swap push and the
   worktree fetch of `fetch.rs` and `push.rs` serve the documents branch `tsk/docs`, and
   stay with their tests, now run against that branch.

## Consequences

- A feature is built once. Its conformance case runs once.
- A user who needs a file ledger uses tsk 0.15.1.
- `docs/domain/ledger-layout.md` does not describe the file layout.
