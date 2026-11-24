# 19. Publish less often, by rule

Date: 2026-10-21

## Status

Accepted. Decided by the maintainer on 2026-10-18 and 2026-10-20 (a mission on performance). Built
in 0.24.0. ADR 0014 (Dolt is the store) and ADR 0017 (the ledger is a file remote carried
by plain git) stand. This ADR changes when `tsk` pushes, and nothing about how.

## Context

A publish costs a fetch check, a Dolt push and a git push. Through a 330 ms network shim
that is 0.8 s, and on the live origin it is 1.7 to 1.9 s. Before 0.24.0 four thread
commands paid it on top of the work they did: `start`, `pause`, `stop` and the binding
changes of `resume`, `detach` and `set mission`. The record commands (`tsk mission`,
`task`, `decision`, `question`, `ledger doc put`) never pushed, but the skills told an
agent to run `tsk ledger push` after them, so a session paid the publish many times.

The maintainer ruled on 2026-10-18 that a write must never wait for origin and that tsk should push
less often. On 2026-10-19 he chose to push at the end of a session, as beads does, and
noted that conflicts arise only from new numbers in the same mission and from edits to the
same field of the same row, because two actors do not work the same task. The cost of the
rule is a window: a container reclaimed before a publish loses the records written since
the last one.

## Decision

1. **A record write never pushes.** It changes the local ledger store and returns.
2. **Records are published at four points, and only there.**
   - Thread start: the claim and the binding. Claims must be prompt, so that two actors do
     not take the same task.
   - Thread pause, and thread stop: the hand-off.
   - The end of the session: a best-effort `SessionEnd` hook, and the `Stop` hook.
   - When asked: `tsk ledger push`.
3. **Every publish includes every local change.** `tsk ledger push`, `thread start`,
   `thread pause` and `thread stop` commit the whole local store, so the records written
   since the last publish go out with the next one.
4. **A claim is a write that another actor must see at once.** Two writes are claims:
   - `tsk thread start`, which publishes by itself.
   - Setting a task or a mission to `in-progress` to take it. The command is a record
     write and does not push, so the skills tell the agent to run
     `tsk ledger push "Claim <mission> <task>"` straight after it.

   Every other write is progress and waits: a task marked `done`, a task added, a decision
   recorded, a question asked or answered, a mission field changed, a document written.
5. **`thread resume`, `detach`, `set mission`, `skip` and `prune-bindings` do not push.**
   `resume`, `detach` and `set mission` print `note: saved in the local ledger store; it
   goes out with the next push ...` on stderr. Their stdout does not change. `skip` and
   `prune-bindings` already wrote locally.
6. **The event queue keeps pushing.** `tsk events append`, `append-batch` and
   `advance-watermark` hand an external message to another process. They are not progress
   on a task, and a consumer on another machine reads the queue from origin.
7. **The `SessionEnd` hook publishes if there is something to publish.**
   `plugin/hooks/session-end.sh` reads `tsk ledger status --local`, which does not contact
   origin, and runs `tsk ledger push "End of session"` under a timeout of 8 s
   (`TSK_SESSION_END_TIMEOUT_SECS`) only when the store has changes or unpushed commits.
   It exits 0 whatever happens. GitHub Copilot CLI gets the same script under its
   `sessionEnd` event.
8. **The `Stop` hook requests a publish when there is something to publish.** (Replaced in
   0.25.0 by [ADR 0020](0020-publish-in-the-background-with-a-detached-one-shot.md): the
   hook now publishes in the background and does not request one from the agent.)
   `tsk thread guard` blocks with a request for `tsk ledger push` when `tsk ledger status
   --local` shows unpushed changes, and prints nothing otherwise. It does not block again
   when the hook input has `stop_hook_active` set, so an offline origin cannot keep a
   session open. The unbound-thread check runs first and is unchanged.
9. **Stale reads are acceptable.** A session sees another actor's work after that actor
   publishes and the session next fetches. A session start and `thread list` fetch, as
   before.

## Not decided here

Running `thread pause` in the background stays a future option. A periodic publish stays
open too.

## Consequences

- A `resume`, a `detach` and a `set mission` cost the fetch check and no push. Measured
  numbers are in [2026-10-21-publish-by-rule.md](../arch/2026-10-21-publish-by-rule.md).
- A session that ends before any publish point loses its records if the container is
  reclaimed. The `SessionEnd` hook is best effort: it does not run when the container is
  killed. The `Stop` hook requests a publish at the end of a turn, so the window is one turn when the
  agent follows it.
- A binding made by `resume` is not visible to other actors until a publish point. The
  takeover warning reads continuation entries, which `pause` publishes, so the warning
  does not depend on a binding being published.
- Two actors can take the same task if the second one does not see the first one's claim.
  The claim of a task is published by `tsk ledger push` straight after it is set, and the
  second actor sees it after its next fetch (a session start, or `tsk ledger fetch`).
- A session with unpushed changes reads origin's state only when it publishes. The
  refresh of a thread command, a session start and `thread list` keeps local changes and
  does not merge origin into them (`tsk ledger fetch` fails while they exist). A clone that must
  see another actor's claim while it contains unpushed work runs `tsk ledger push` first,
  which merges. This is the stale read that the maintainer accepted.
- An older plugin that directs an agent to push after every write still works. It spends
  publishes that the rule would save.

## Amendment, 2026-10-22: thread pause stays synchronous

Decided by the maintainer on 2026-10-22. Recorded here later.

`tsk thread pause` pushes before it returns. Its budget is 2 s, not 1 s. A `git push`
through the cloud proxy costs 1.2 to 1.4 s whatever its size, so 1 s cannot be met while
pause pushes. Pause runs in two cases:

1. **At the end of an automated run that exhausts its context.** Nobody waits, so 1.7 s
   costs nothing. The container may be reclaimed right after the run, so a push in the
   background could be killed. The hand-off is the whole purpose of pause, so it must be
   on origin when pause returns.
2. **Before `/clear` in a supervised session.** A person waits. `/clear` keeps the same
   container, so the ledger store contains the hand-off on disk, and a resume in that
   session reads it locally. Only other actors, or a later container, wait for the push.
   The cost is one wait of about 1.7 s for each `/clear`.

A `--background` option for supervised use is a possible later addition. The `Stop` hook
publishes in the background ([ADR 0020](0020-publish-in-the-background-with-a-detached-one-shot.md));
pause does not.
