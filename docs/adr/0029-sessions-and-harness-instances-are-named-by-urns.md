# 29. Sessions and harness instances are named by URNs in the tsk namespace

Date: 2026-10-30

## Status

Accepted. Amended by ADR 0036.

## Amendment, 2026-12-28

ADR 0036 removes the commit trailer of decision 3. tsk writes no `Agent-Session` trailer.
The session URN and the other decisions do not change.

## Context

A commit made in a Claude Code cloud session has the trailer
`Claude-Session: https://claude.ai/code/session_<id>`. The trailer is the trace from a
commit back to the session that made it. It has three faults:

- The trailer key names one vendor. tsk runs under more than one harness: Claude Code in the
  cloud, Claude Code on a machine, Copilot CLI today, and others such as pi later.
- The value is a URL that only a cloud session has. A CLI session has an ID and no URL.
- A session ID is minted by its harness and is unique only within that harness. Claude
  Code cloud mints `cse_…`, Claude Code CLI mints a UUID, Copilot mints its own. Two
  harnesses can mint the same string, so a bare ID is ambiguous for ever.

tsk also names a harness instance (see `docs/domain/ubiquitous-language.md`) with a key:
the cloud session ID, or `<clone-id>/<worktree-name>` for a code worktree. An older URN,
`urn:tsk:cloudsession:<id>` or `urn:tsk:worktree:<name>`, survives as the fallback value
of `written_by` in a continuation entry. It predates the term "harness instance", and its
worktree form has no clone ID.

A commit trailer stays as long as the history. The form chosen here cannot change later
without a rewrite.

## Decision

1. **A session is named by a URN of five colon-separated segments:**

   ```
   urn:tsk:session:<harness>:<id>
   ```

   `<harness>` names the harness that minted the ID. `<id>` is the ID as that harness gives
   it, and may itself contain colons: a reader splits on the first four colons only.

2. **A harness instance is named by a URN of the same shape:**

   ```
   urn:tsk:instance:<kind>:<key>
   ```

   `<kind>` is `cloud` or `worktree`, the two kinds the `instances` table contains. `<key>` is
   the instance key: the cloud session ID, or `<clone-id>/<worktree-name>`. This form
   replaces `urn:tsk:cloudsession:<id>` and `urn:tsk:worktree:<name>`. A reader accepts the
   old forms, because stored continuation entries contain them.

3. **The commit trailer is `Agent-Session`, and its value is the session URN.**

   ```
   Agent-Session: urn:tsk:session:claude-cloud:cse_<id>
   ```

   It replaces `Claude-Session`.

4. **The prefix and the segment count are fixed. The set of harness names grows.** A new
   harness adds a name. No old commit changes. The names in use are listed under
   Consequences.

5. **The reverse lookup from a session to its harness instance is a ledger record.** A
   cloud session ID is also its instance key, so that case needs no record. A code
   worktree runs many sessions, one for each start and each `/clear`, so the `SessionStart`
   hook records the session URN, the instance key and the start time.

## Consequences

- The trailer and the URNs name no vendor. The same form serves Claude Code, Copilot, pi
  and a harness that does not exist yet.
- The URN shows a reader which harness to ask about an ID, without a table.
- A person cannot open the URN as a link. tsk derives the URL for a cloud session on
  request. The link is derived, not stored.
- `urn:tsk:instance:` uses the word "instance" alone, where the domain term is "harness
  instance". The namespace `urn:tsk:` supplies the qualifier, so the segment stays short.
- The harness names are `claude-cloud`, `claude-cli`, `copilot-cli` and `pi`. Claude Code in
  the cloud and Claude Code on a machine are two harnesses: they mint different ID forms
  and a reader looks each up in a different place.
