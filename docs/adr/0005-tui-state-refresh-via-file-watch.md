# 5. TUI State Refresh via File Watch

Date: 2026-03-08

## Status

Superseded by [ADR 0006](0006-tui-state-refresh-via-daemon-polling.md).

## Context

The TUI needs to reflect state changes made via the CLI (e.g. `tsk thread start`, `tsk thread switch-to`) immediately, without the user having to take any action.

The initial implementation polled the daemon via Unix socket every 2 seconds. This means a CLI command causes a visible lag before the TUI updates, which is unacceptable UX for an interactive tool.

Three options were considered:

1. **Shorter polling interval**: reduce the socket poll from 2s to e.g. 100ms. Simple, but still not instant, wastes resources when nothing changes.

2. **Watch `index.json` for changes**: use OS-native file system events (kqueue on macOS, inotify on Linux) to trigger a re-fetch the moment the daemon writes state. Instant, zero polling overhead, no protocol changes.

3. **Daemon push over a persistent socket**: the daemon maintains subscriber connections and broadcasts state changes to all listeners the moment they occur. Event-driven, no file I/O in the hot path, works over the network if needed in future. Requires protocol changes.

## Decision

Implement option 2 (file watch on `index.json`) using the `notify` crate.

- The TUI watches the `tsk/` directory (non-recursively) using `recommended_watcher`, which resolves to `kqueue` on macOS and `inotify` on Linux.
- On any file system event, the TUI drains the channel and re-fetches threads from the daemon via the existing `thread.list` socket call.
- A 100ms key-event poll replaces the 2s poll, keeping the UI responsive to keypresses.
- The `notify` watcher watches the parent directory rather than `index.json` directly, so it works even before the file is first created.

## Consequences

- Updates appear immediately after any CLI command, with no perceptible lag.
- Adds the `notify` crate as a dependency (kqueue/inotify, no daemon threads, low overhead).
- The daemon socket is still used for reads (`thread.list`), with no direct file parsing in the TUI.
- State changes made by other processes (or direct file edits) will also trigger a refresh.
