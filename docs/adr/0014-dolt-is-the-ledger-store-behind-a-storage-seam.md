# 14. Dolt is the ledger store, behind a storage seam

Date: 2026-10-09

## Status

Accepted. Amends ADR 0012: git stays the only shared transport, and Dolt becomes the store
that git transports. Amends ADR 0007: the markdown
projection is deferred, and Dolt replaces the NDJSON event log as the source of truth.
ADR 0010 stands: the ledger stays a branch.

## Context

A git branch of Markdown and JSONL files merges by line, has no query and has no
abstraction over remotes. The ledger is kept in a binary store, with markdown as a
projection published for humans.

Dolt 1.88.2 pushes a database to this repository over git from a Claude Code
cloud session, once its data ref is a branch under `refs/heads/*`. Two writers
merge rows and cells, a stale push is rejected, and a same-cell edit stops with a
queryable conflict table.

Dolt has a Go core, so tsk calls the `dolt` binary as it already calls `git`.

## Options considered

| Option | What it is | Finding |
|---|---|---|
| A. Native Dolt behind a seam | A storage trait in the `tsk` binary. Dolt is run as an external binary and synced over git on a `refs/heads/*` branch | Works from the cloud. Keeps tsk's distributed model. Reversible through the seam |
| B. Beads for Navigation only | IDs, atomic claims and the ready queue from beads. tsk owns the rest beside it | Waits on a fork merging upstream. Two models in one store |
| C. Propose tsk's concepts to beads and BDP | A Mission, Objective or Report Type as a BDP proposal | Costs days. Tests whether beads' users want tsk's ideas. Not a storage decision |
| D. Run the token-saving experiment first | Test the four-dimension claim, then decide the store | The prior question. It does not block A |
| E. Full beads substrate | tsk as a layer over beads and BDP, "built on beads" | BDP serves reads only. One writer per Scope. Beads cannot push from a cloud session. tsk's concepts become JSON metadata in beads' schema |
| F. Keep the git ledger as it is | Markdown and JSONL files, merged by git | Zero dependency, readable in any git viewer. No row or cell merge, no query, no abstraction over remotes |

## Decision

1. **Dolt is the ledger store.** Missions, threads, continuation entries, bindings and
   external events are rows in a Dolt database. A mission briefing's body is a text
   column containing Markdown.
2. **A storage seam in the `tsk` binary.** One trait names every read and write the
   ledger supports, and the Dolt store implements it. The seam keeps the store
   replaceable.
3. **Dolt runs as an external binary**, as `git` does. tsk does not link Dolt.
4. **Git stays the transport.** The Dolt database syncs to the repository's
   `tsk/ledger` branch, or a branch beside it, with `dolt remote add --ref
   refs/heads/<branch>`. No custom ref, no server and no account are needed. A server is a
   potential future evolution (see the last section).
5. **No projection layer in the first step.** Agents read and write the ledger through
   `tsk` commands, which print Markdown and JSON. A projection for humans follows when a
   human needs one.
6. **Beads is not adopted.** Revisit when BDP writes and user-installed Types are in
   upstream beads, and after the token-saving experiment has run.

## Consequences

- The `SessionStart` hook installs the `dolt` binary as it installs `tsk`.
- `index.md` and the briefings stop being files an agent opens. `CLAUDE.md`, the
  skills and the user guide change to name the `tsk` commands that print them.
- `tsk ledger push` becomes a Dolt commit and push with the same compare and swap. A
  same-cell conflict appears in Dolt's conflict tables, and the binary reports it.
- The ledger's history in git becomes Dolt's history. Git shows one commit per push,
  with opaque table files. `dolt log` and `dolt diff` show the record-level history.
- The dependency on the `dolt` binary is the first dependency beyond git since ADR
  0012. The seam is what makes that reversible.

## Potential future evolution: a server in place of branch storage

Because the ledger sits behind the storage seam, a deployment that already runs a
server could use it. In a corporate or enterprise setting, a Dolt server, or a tsk server, could replace
the branch storage mechanism, so the ledger would need no `tsk/ledger` branch.

Git stays the transport, because it needs no server, no account and nothing installed beyond
`git` and `dolt`, and it works in a Claude Code cloud session. Open: Dolt's own server or
a tsk server, whether a cloud session keeps the branch transport, and how the seam names a
transport that is not git.
