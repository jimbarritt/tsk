# 9. The ledger worktree is checked out outside the git directory

Date: 2026-09-17

## Status

Amended by [ADR 0035](0035-ledger-state-is-in-one-home-per-repo-outside-the-code-repo.md): the ledger worktrees are worktrees of a bare clone in a ledger home, one per repo. They are not worktrees of the code repo.

Accepted. Refines ADR 0008, which stands. Only the checkout location changes.

## Context

The ledger worktree first sat inside the repository's `.git/` directory. Anything under `.git/` is per-clone and untracked, with no `.gitignore` entry to maintain and no way to leak into `main`. The location failed for other reasons:

1. **It reads as tampering with git internals.** A path that contains `/.git/` is git's private state, not a place to edit files.
2. **Tooling treats the path the same way.** The auto-mode permission classifier of Claude Code escalated `Edit` calls against that path to a human prompt, while `git commit` and `git push` from the same session ran unprompted. Every ledger update then needed a human approval, which prevents unattended operation.
3. **Local disk pollution was the original concern.** Keeping the checkout out of `.git/` must not scatter directories through the repository or the home directory.

## Decision

Check the worktree out under the XDG state home, in one directory for each clone:

```
${XDG_STATE_HOME:-$HOME/.local/state}/tsk/repos/<clone-id>/
```

- **It is a linked worktree**, not a separate clone. The metadata stays in the repository's `.git/worktrees/`, which git manages. A separate clone would have a second object store for no gain.
- **The XDG state home**, not the cache home. The worktree is regenerable from `origin` only while everything in it is pushed. An unpushed edit is not regenerable, and `~/.cache` may be deleted at any time.
- **The path is per clone**, not per machine. A linked worktree is registered to one clone. A fixed path shared by two clones on one machine would make the second clone reset a worktree registered to the first.
- **`<clone-id>` is minted once and stored in `.git/tsk-clone-id`.** A hash of the repository path changes when the clone directory is renamed, which orphans the old worktree. A stored marker survives a rename or a `git worktree move`. Scripts write the file and an agent never edits it.
- **Nexus checkouts are a sibling of `repos/`**, not a child of it: a nexus indexes a territory and does not belong to one repository, so it has a different key.

## Consequences

- The worktree no longer appears anywhere inside the repository. `git worktree list` still shows it.
- A fetch that would reset over a dirty worktree stops, and the uncommitted work stays intact. A commit made without a push gives a clean worktree, so the push recovers that state whenever it runs.
- A path under the old location is stale. The `SessionStart` hook exports `$TSK_LEDGER_WT` again each session, so it corrects itself.
