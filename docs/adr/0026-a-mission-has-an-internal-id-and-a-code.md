# 26. A mission has an internal ID and a code

Date: 2026-10-24

## Status

Accepted. ADR 0022 (numbers per mission) stands.

## Context

A mission is named by the text a person types, such as `M-EXAMPLE-AA`. If every table named a
mission by that text, a rename would change the primary key of the mission and a column in
ten more tables, and in the threads. Renames must be cheap and safe, for example to put a
repo prefix on every mission ID.

Dolt does not merge a table whose primary key changed. A primary key of `missions` that
changes on rename would stop the merge of two clones with `cannot merge because table
missions has different primary keys in its common ancestor`. The primary key of
`missions` therefore never changes.

## Decision

1. **`missions.id` is the primary key and the internal ID.** Every other table names the
   mission by it, and no key changes. A mission gets a random UUID when it is first written.
2. **`missions.code` is the mission ID a person types and sees.** It is a nullable,
   unique column. A `code` that is null reads as the `id`.
3. **A rename changes `code` and nothing else.** A task, a block, a parent link and a thread
   follow because they contain the internal ID. A clone that adds a task to the mission while
   another renames it merges with no conflict.
4. **Commands take and print the code.** `tsk mission list --json` has `uid`, the
   internal ID.
5. **Continuation entries keep the ID they were written with.** A resume reads the mission
   of the thread, which follows a rename.
6. **`tsk mission mv`, `tsk task mv`, `tsk decision mv`, `tsk question mv` and `tsk ledger
   doc mv`** rename or reassign, and print one line per change.

## Consequences

- A rename keeps the internal ID in `id`. Only `uid` in the JSON shows it.
- A new mission can take an ID that a rename freed, because its internal ID differs from the code.
- A text that names an old ID (a task, a decision, a document) is not rewritten by
  default. `tsk mission mv` prints each record that mentions it, and `--rewrite` replaces
  the ID in record text.
- The new mission ID has to pass the rule of `tsk mission create` (`M-` and capitals and
  digits in groups).
