# 17. The ledger is a Dolt file remote carried by plain git

Date: 2026-10-20

## Status

Amended by [ADR 0035](0035-ledger-state-is-in-one-home-per-repo-outside-the-code-repo.md): the directory of the file remote is named `ledger`, a worktree of the ledger home's bare clone.

Accepted. It changes how the Dolt data of a ledger is transferred between clones. ADR 0014 (Dolt is the store) and ADR 0016
(which ref contains the ledger) stand.

## Context

With the `git-remote` layout, the ledger ref contains Dolt's own git blobstore, and
`dolt push` and `dolt fetch` speak to the git remote themselves. Each call runs many git
processes and network round trips. tsk calls the publish at the start and the pause of
every thread, so the cost applies to commands that people wait for.

## Decision

1. **The ledger ref contains a Dolt file remote.** The tree of `refs/heads/tsk/ledger` or
   `refs/tsk/ledger` is a Dolt `file://` remote directory: `manifest`, the table files,
   and zero-byte `LOCK` files. It also contains `.tsk-transport` (the text `file-remote`) and
   a `.gitignore` that ignores `LOCK` and `oldgen/LOCK`.
2. **tsk keeps that directory as a worktree of the ledger home's bare clone**, beside the
   ledger database and the documents worktree, at
   `${XDG_STATE_HOME:-$HOME/.local/state}/tsk/ledgers/<key>/ledger`. The ledger
   store's Dolt remote `origin` is `file://<that directory>`. Dolt never starts git.
3. **tsk synchronises the directory with plain git.** A fetch is `git fetch` of the ledger ref,
   `git reset --hard` of the directory to the fetched commit, then `dolt fetch`. A publish
   is the documents push, then `dolt push` into the directory, a commit of the directory,
   and a plain `git push`. The push is never forced and uses no lease.
4. **A rejected push means origin moved.** The publish then repeats from the fetch:
   reset the directory to origin's tip, `dolt fetch`, the existing renumbering and
   `dolt merge`, `dolt push`, commit, `git push`. Conflicts stop the command with exit 1
   as before. The limit is 10 attempts, with a random wait of 50 to 250 ms between them.
5. **The layout is named by the ref.** `.tsk-transport` marks a file remote. A ref without
   it has the older layout, `git-remote`. A clone's own store names its transport by the
   URL of its `origin` remote: `file://` or `git+`.
6. **A new ledger uses `file-remote`.** `TSK_LEDGER_TRANSPORT=git-remote` makes a new
   ledger use the older layout. The older code path stays as the fallback. A clone of an
   existing ledger takes the layout the ref has.
7. **Compaction is a tree-replacing normal commit.** `dolt gc` and a push into an empty
   directory give the same root hash. A normal commit whose tree is that result
   replaces the old tree. Other clones see a pull that changes nothing. Nothing forces a
   ref. tsk does not run it.

## Why plain pushes

A plain push needs no force and no lease, so it works on every host, and a stale writer is
rejected by git itself. The cost is the retry loop, which the ledger already needed for
the data.

## Consequences

- A publish costs one `git fetch` (skipped when the up-to-date check finds origin
  unchanged), a local `dolt push` and one `git push`.
- The ref contains one more kind of file than before, and a person who browses the branch on
  GitHub sees Dolt table files, as they did in the blobstore.
- A process that dies between `dolt push` and `git push` ends with the directory ahead of
  origin. tsk clears its record of the last fetched commit before the `dolt push`, so the
  next command fetches, resets the directory, and sends the push again.
