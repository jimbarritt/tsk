# The URN scheme for the domain types

Every domain type of tsk can be named by a URN in the `urn:tsk:` namespace. ADR 0029 sets the forms for a session and a harness
instance, and the rules of the scheme.

## Rules

1. The prefix is `urn:tsk:`. The segment after it names the type, in the singular and in
   lower case, with the domain term of the ubiquitous language: `session`, `instance`,
   `actor`, `thread`, `mission`, `ledger`.
2. Each type has a fixed number of segments. A reader splits on that number of colons only,
   so the last segment may itself contain colons.
3. A form never changes once a URN of it is stored or written into a commit. A type that
   needs a different form gets a new type segment.
4. A set of names inside a segment may grow: the harness names of a session, the kinds of
   an instance. A new name adds to the set and changes no stored URN.
5. A URN names one thing for ever and across ledgers. A type whose identifier is unique only
   inside one ledger has the ledger's identifier as a segment. A type whose
   identifier is a short number that a publish can change (ADR 0022) is named by a stable
   identifier instead.

## Forms

| Type | Form | Segments after the type |
|---|---|---|
| Session | `urn:tsk:session:<harness>:<id>` | the harness that minted the ID, then the ID |
| Harness instance | `urn:tsk:instance:<kind>:<key>` | `cloud` or `worktree`, then the instance key |
| Actor | `urn:tsk:actor:<uid>` | the actor's uid |
| Ledger | `urn:tsk:ledger:<ledger-id>` | the ledger's identifier |
| Thread | `urn:tsk:thread:<ledger-id>:<thread-id>` | the ledger, then the thread ID |
| Mission | `urn:tsk:mission:<ledger-id>:<mission-id>` | the ledger, then the internal ID `missions.id`, never the code |
| Task | `urn:tsk:task:<ledger-id>:<uid>` | the ledger, then the task's uid |
| Decision | `urn:tsk:decision:<ledger-id>:<uid>` | the ledger, then the decision's uid |
| Question | `urn:tsk:question:<ledger-id>:<uid>` | the ledger, then the question's uid |
| Document | `urn:tsk:document:<ledger-id>:<id>` | the ledger, then the 8 hexadecimal character id in the file name |
| External ticket | `urn:tsk:ext:ticket:<system>:<id>` | the tracker (`linear`, `jira`), then the tracker's ID |

The harness names in use are `claude-cloud`, `claude-cli`, `copilot-cli` and `pi`
(ADR 0029). The instance key is the cloud session ID, or `<clone-id>/<worktree-name>`.

### Reason for each form

- **Session and instance** have the harness or the kind, because an ID is unique only
  within the harness that minted it, and two harnesses can mint the same string.
- **Actor** has the uid alone. A uid is a UUID, unique everywhere, and the name is not
  in the URN because a name can change (ADR 0030).
- **Ledger** needs an identifier. The manifest has `repo_id`, which is a nexus
  entry ID, absent for an in-repo ledger, and unique only inside one nexus. The manifest
  key `ledger_id` is a UUID minted when the ledger is created.
- **Thread** has the ledger, because a thread ID is 8 characters unique only among the
  threads of its ledger.
- **Mission** has the ledger and the internal ID, because the code a person types is
  renamed by `tsk mission mv` (ADR 0026) and a mission code is unique only within a ledger.
- **Task, decision and question** are numbered per mission, and a publish that merges can
  renumber the new rows of a clone (ADR 0022), so the number is not the name. Each row has a
  `uid`, a UUID minted when the row is first written. A renumbering keeps the uid, and the URN follows the
  row. A record moved to another mission with `tsk task mv`, `decision mv` or `question mv`
  is a new row with a new uid. The old URN names a record that no longer exists.
  The column has no unique key, because a moved record is written under its new mission
  before the old row is removed.
- **Document** has the ledger and an id of 8 lowercase hexadecimal characters, unique
  within the ledger. The id is part of the file name, before the last extension
  (`report-x.3f2a9c1e.md`), so a document has an identity and the index of the
  record side can be rebuilt from the branch. `mission_documents.doc_id` links by the id and
  `path` is the current path, so `tsk ledger doc mv` renames a file and keeps every link
  and the URN. An id is minted at the first `doc put` of a path.

## Where a URN is used

- A commit trailer: `Agent-Session: <session URN>` (ADR 0029), and the actor trailer,
  `<actor URN>` in place of a plain name, so a commit still names the right
  actor after a rename.
- `written_by` of a continuation entry: the session URN (ADR 0030). A reader also
  accepts the instance key and the instance URN, and the two forms in Reading a URN.
- A task claim: the actor URN and the session URN.
- The session start context: the thread, the session URN, the instance URN and the actors
  (ADR 0030 decision 8).
- The `--json` output of a record prints its URN beside its ID: `tsk actor list`, `tsk
  thread list` and `tsk mission list`, a task, a decision and a question in `tsk
  mission list <id> --json`, and a linked document (`urn` and `id` beside `path`
  and `role`). `tsk ledger id` prints the ledger's.
- A link from one ledger to a record of another, which a nexus-level view needs, uses the
  thread or mission URN with the ledger in it.

## Reading a URN

A reader takes the type from the second segment and splits the rest on the number of colons
that type has. Unknown type: the URN is not tsk's, and the parse reports that. A reader of
`written_by` also accepts `urn:tsk:cloudsession:<id>` and `urn:tsk:worktree:<name>`, and
`urn:tsk:instance:<kind>:<key>`. Those
name an instance, not a session, and a reader that needs the session treats them as an
unknown session of a known instance.
