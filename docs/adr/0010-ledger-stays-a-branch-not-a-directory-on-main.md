# 10. The ledger stays a branch, not a directory on `main`

Date: 2026-09-22

## Status

Accepted. Refines ADR 0008 and ADR 0009, both of which stand: the ledger is still
`refs/heads/tsk/bootstrap`, checked out at the fixed worktree path ADR 0009 sets. This
ADR records the decision between a branch and a directory.

## Context

The ledger could be a `.tsk/` directory committed directly on `main`, beside the code it tracks,
rather than a separate branch fetched and pushed through
`ops/local/fetch-bootstrap-ref.sh` and `ops/local/push-bootstrap-ref.sh`.

The ledger can live in these places:

1. **A separate branch** (`tsk/bootstrap`, the current design, ADR 0008). The ledger's
   commit history is independent of `main`'s.
2. **A directory on `main`** (`.tsk/`). Every ledger write is a commit on `main`,
   interleaved with the code history beside it.
3. **Fully external to the repository**, addressed rather than fetched: a store outside
   any git history the repo owns, reached over a protocol instead of `git fetch`. The
   nexus is the current candidate shape for this, already recorded as its own idea,
   "tsk metadata in the nexus, not the repo",
   `future-missions-tbd.md` on `tsk/bootstrap`, 2026-09-16.

## Decision

Keep the ledger on a separate branch. Reject option 2 for this repo. Leave
option 3 open.

**Why not `.tsk/` on `main`.** `.tsk/` is the simpler mechanism: no second branch, no
fetch/push scripts, no fixed worktree. It mixes two kinds of commit on one line of history. `main`'s history is
meant to read as the product's development, one commit per meaningful code change. A
mission's bookkeeping, an idea captured, a continuation state entry appended, a
task's status flipped, is frequent, small, and not development in that sense. The maintainer's
words for what this produces: "lots of minor commits of agent chatter." Every one of
those appears in `git log main`, `git blame`, and every PR built off `main`, which hides the
development commits a reader of the product's history needs. The branch keeps that
chatter on a separate line, and `main`'s history stays a record of the
product changing.

The domain model states the same argument:
`docs/domain/ubiquitous-language.md` under Ledger, "distinguished
from the artefacts: the artefacts are what a mission builds, the ledger is the account
of the building. A change to one leaves the other untouched, and neither appears in the
other's diff." A `.tsk/` directory on `main` breaks that second sentence directly: a
ledger write would appear in the artefact's diff, on the artefact's branch,
every time.

**Why option 3 stays open.** Pulling the ledger fully
outside the repository, addressed over a protocol rather than fetched as a git ref, is a
different kind of change from choosing branch over directory: it changes what "the repo"
needs to contain and where inside it the ledger is. The question is tracked
separately, and this ADR does not settle it. Both the branch and a `.tsk/` directory keep
the ledger inside this one repository. The external option keeps it outside, so it stays open.

## Consequences

- No change to the mechanism in place. `tsk/bootstrap`, ADR 0008 and ADR 0009's
  worktree, and the fetch/push scripts are unaffected.
- The mission for the official ledger inherits this decision as a constraint on its
  design: the ledger tree layout, manifest format, and push/pull protocol it defines are
  scoped to a separate branch, not a directory on `main`. Whether the *official* ledger
  (as opposed to this bootstrap scaffolding) uses `refs/heads/*` or something else is
  still a question for that mission; this ADR settles branch-versus-directory.
- The external-substrate option, "tsk metadata in the nexus, not the repo," is unaffected
  by this decision and remains open future work, tracked where it already was.

## References

Refines
[ADR 0008](0008-bootstrap-data-on-a-detached-branch-not-a-custom-ref.md) and
[ADR 0009](0009-bootstrap-worktree-outside-the-git-directory.md). Connects to
`docs/domain/ubiquitous-language.md` under Ledger, and to "tsk metadata in the nexus, not
the repo" on `future-missions-tbd.md`.
