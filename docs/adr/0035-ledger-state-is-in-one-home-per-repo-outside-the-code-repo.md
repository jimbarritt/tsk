# 35. The ledger state is in one home per repo, outside the code repo

Date: 2026-11-18

## Status

Accepted. It amends ADR 0009 (the documents worktree is a worktree of a
bare clone that tsk creates, not of the code repo, and not per clone), ADR 0016 (the names of
the nexus refs), ADR 0017 (the directory of the file remote), ADR 0018 (one Dolt server per
home), ADR 0025 (the hook scope is unchanged, the worktrees are elsewhere) and ADR 0034 (one lock
per ledger home, not per clone). ADR 0023 (a tsk older than the ledger updates itself) is
used unchanged. [The ledger layout](../domain/ledger-layout.md) has the rules and the
step lists.

## Context

A ledger kept in the code repo adds linked worktrees, refs and git data to that repo, and
gives each clone its own copy of the ledger. Two clones, or a clone and a linked code
worktree, then have two stores that a push has to merge.

The decision places both worktrees on a bare clone that tsk creates and keeps one copy of a
ledger per repo on a machine.

## Decision

### 1. A ledger home, outside the code repo

```
<state>/ledgers/<key>/
  .tsk-home      marker: layout, the nexus the home belongs to
  git/           tsk's bare clone: the ledger and documents git data and refs
  ledger-db/     the Dolt database
  ledger/        worktree of git/ with the Dolt file remote
  docs/          worktree of git/ with the documents
  scratch/ push.lock ledger-ref remote-tips dolt-server.* ...
```

The code repo keeps `.git/tsk-clone-id`, `.git/tsk-repo-id` and `.git/tsk-ledger-home`, the
name of its home. It has no ledger worktree, no ledger ref and no ledger git data. tsk does
not run `gc` or `prune` in the code repo.

### 2. Naming a home

- A ledger in a nexus: the nexus entry id. Every clone and every linked code worktree of the
  repo on a machine shares the home.
- The same entry id in a second nexus: `<id>~<hash8>`, where `hash8` is the first 8 hex
  characters of the SHA-256 of the identity of the nexus URL. `~` cannot appear in a repo id,
  so the names never collide. `.tsk-home` records the identity of the first nexus.
- A ledger in its repo: `_<clone-id>`. It has no identity that is stable across clones (an
  origin URL can be a local path), so its home stays per clone. `_` cannot start a repo id.

`.git/tsk-clone-id` is the identity of a clone inside the ledger (actor names, the
binding instance, `harnesses/<clone-id>`).

When the ledger of a clone resolves to a key other than the home the clone used, the home
that the clone used is inspected. Unpushed Dolt commits, uncommitted rows, uncommitted
documents or unpushed documents commits stop the command and name the commands
that resolve it (`tsk nexus move-ledger`, or `tsk ledger discard`). A store with no rows and only its creation
commits, and a pushed home, are left as they are with a note.

### 3. One writer, one server, one working set per home

`push.lock` and the Dolt server of ADR 0018 belong to the home. Two clones of one repo
serialise their writers, and one server serves both. The Dolt working set is shared:
an uncommitted change in one clone is visible in the other, and `tsk ledger discard` in
either drops it.

The per-clone files that git configuration names by absolute path are in
`<state>/repos/<clone-id>/`: `harness-names`, `robot-signing-key`, `robot-allowed-signers` and
`hooks/`. `config.worktree` of every code worktree contains `user.signingkey` and
`gpg.ssh.allowedSignersFile` as absolute paths, so relocating them would break signing.

### 4. Ref names in a nexus

| | custom | branches |
|---|---|---|
| data | `refs/tsk/ledgers/<id>/ledger` | `refs/heads/ledgers/<id>/ledger` |
| documents | `refs/tsk/ledgers/<id>/docs` | `refs/heads/ledgers/<id>/docs` |

Git cannot contain a ref and a folder of one name together. Both refs of a ledger are under
`ledgers/<id>/`, so the documents ref is named `docs`. The refs of a ledger in its repo
are `tsk/ledger` and `tsk/docs`.

### 5. Older tsk binaries stop, then update themselves

- The nexus entry has a marker in `ledger_refs`:
  `<mode>-v2`, a newline, and `error: unsupported ledger version 16 in the nexus entry (ledger ref
  layout 2); this tsk supports up to ledger version 15. Update tsk`. An older tsk reads
  the value with a strict parse that accepts only `branches` and `custom`, so it fails before
  any ledger work, in every command, and embeds the whole value in its error. The second
  line starts as the unsupported-version error of ADR 0023, so the older tsk updates itself
  and runs the command again. With `TSK_AUTO_UPDATE=never`, and in the hook commands, it
  stops with the error. The current tsk reads only the text before the first newline.
- The number 16 is the generation of the ref layout of the entry. It is not a Dolt
  manifest version. The manifest is at layout 15, and `DOLT_SUPPORTED_VERSIONS` is `[15]`.
  A manifest bump would also force every older tsk that uses a ledger in its repo to
  update, and would not protect a nexus ledger, because an older tsk never reads the refs
  of the entry.
- The server rule is a second protection. With `ledgers/<id>/ledger` present, no client can create
  `ledgers/<id>`. An older tsk that bypasses the marker (`TSK_LEDGER_REFS` in its
  environment returns before the entry is read) creates a local, unpublished ledger,
  and its push is rejected. The remote is never forked.

### 6. The bare clone of a ledger in its repo

A bare clone has no `origin`. For a ledger in its repo, tsk sets `remote.origin.url` and
`pushurl` from the code repo (`git remote get-url`, so `url.*.insteadOf` applies, with a relative path
made absolute), and copies the effective values of `core.sshCommand`, `credential.*`,
`http.*` and `protocol.*`, read in the code repo so that `includeIf` blocks apply. A value
set for one command (`-c`, the environment) is not copied. `url.*` is not copied: the resolved
URL already includes the rewrite. The copied keys are listed in `tsk.copiedkeys`, and a key that the
repo drops is dropped. The copy is read again when a git configuration file of the repo or the user
changes in size or time. A setting outside this list does not follow.

## Consequences

- One copy of a ledger per repo per machine. Writers in two clones, or in a clone and a
  linked code worktree, share one lock, one server and one working set.
- `git worktree list` in the code repo lists no ledger directory. `git for-each-ref` lists no
  ledger ref. The code repo's object database contains no ledger git data.
- A ledger in its repo that `tsk nexus move-ledger` copies into a nexus has its home renamed
  to the id of the entry, and its store points at the refs of the entry.
- A tsk that updates itself because of the marker needs a release that reads the marker. The
  cloud `SessionStart` hook installs it when `plugin/tsk-version` names it.

## Rejected alternatives

- **A Dolt manifest bump to layout 16.** Forces an update on every user of a ledger in a repo for
  nothing, and does not protect a nexus ledger.
- **Relocating the signing key and the signers file into the home.** Breaks `config.worktree` of
  every code worktree. Rewriting all of them edits user git configuration in many places.
- **One shared home for all nexus URLs.** A second nexus with the same entry id gets its own
  home, so a changed URL cannot mix two ledgers.
