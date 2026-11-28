# 23. A tsk older than the ledger updates itself

Date: 2026-10-23

## Status

Accepted.

## Context

The ledger records its layout version. A `tsk` older than the ledger stops with
`unsupported ledger version` and names `tsk self-update`. Several sessions share one
ledger, and a session can be halfway through its work with a `tsk` older than the ledger.

A command that fails because the ledger is newer prints a warning and runs the update.

## Decision

1. **Only the unsupported-layout error starts an update.** When a command stops because
   the ledger layout is newer than this `tsk` supports, `tsk` warns, runs the same update
   as `tsk self-update` (by the method it was installed with: Homebrew, Cargo or a
   release binary), and runs the command again with the new binary.
2. **The hook commands never update.** `tsk thread session-start` and `tsk thread guard`
   run inside hooks, where an install would delay the session or fail without a person to
   see it. They keep the error.
3. **A loop guard stops a second update** for the same command (`TSK_AUTO_UPDATED`). If
   the new binary still cannot read the layout, the command prints the error and one
   extra line, and stops.
4. **The update can be switched off.** With `TSK_AUTO_UPDATE=never` or
   `TSK_NO_UPDATE_CHECK=1`, the command prints the error and stops.

## Consequences

- A session in the middle of its work continues when the ledger is newer than its `tsk`.
- An update can be applied in a session without a person choosing it. The warning line
  says so.
