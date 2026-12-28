# 36. A reference between the ledger and a code repo points from the ledger to the commit

Date: 2026-12-28

## Status

Accepted. It amends decision 3 of ADR 0029.

## Context

A ledger can be private while the code repo it manages is public. An identifier of the ledger
that is written into the code repo is then public. A session URN, a mission ID, a task ID and
a thread ID are such identifiers. A commit message stays as long as the history, so the
identifier cannot be removed without a rewrite.

## Decision

1. **A reference between the ledger and a code repo points from the ledger to the commit
   hash.** A commit has no reference to the ledger. tsk writes no `Agent-Session` trailer.

2. **No mission ID and no task ID of a ledger is written into a repo that tsk manages.** This covers
   commit messages, branch names, tags, code, tests, documents and comments. Examples and
   tests use the test data scheme: `M-XXX-EXAMPLE-AA` and `M-EXAMPLE-AA`.

The session URN of ADR 0029 does not change. The ledger names a session by its URN.

## Consequences

- The `commit-msg` hook of a robot session removes the `Claude-Session`, `Agent-Session` and
  `Co-Authored-By: Claude` trailers, and adds the `Co-authored-by` trailer of a supervised
  session. Commit signing does not change.
- A `commit-msg` hook that an earlier tsk wrote calls the installed `tsk`, so an update of the
  binary stops the trailer. The next `tsk thread session-start` rewrites the hook.
- A lookup from a session to its commits needs a ledger record that lists commit hashes.
  tsk does not have this record yet, so no record links a new commit to its session.
- A commit made before this decision keeps its `Agent-Session` trailer.
