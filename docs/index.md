# Documentation index

Start here to navigate the documentation. An agent with only the repo clone should use this index to find information by topic.

## Top level

- [vision.md](vision.md): thesis behind tsk and the four dimensions of work: Navigation, Delta, Product, Scale.
- [migration-to-global-daemon.md](migration-to-global-daemon.md): historical. Migration guide from per-project daemon to global daemon in tsk 1.6+. ADR 0012 retired the daemon.

## Domain

Core concepts and models that shape tsk's design. Start with ubiquitous language to understand the terminology.

- [ubiquitous-language.md](domain/ubiquitous-language.md): every term tsk uses, with definitions and rejected alternatives. Includes Ledger (a repo's own mission and task data) and Artefact (what a mission builds), the two sides of the split.
- [domain-model-overview.md](domain/domain-model-overview.md): the mission and task model's decided rules, the tsk/the harness split table, and open questions.
- [mission-model.md](domain/mission-model.md): why the mission model is structured this way, grounded in military doctrine.
- [bootstrap-rationale.md](domain/bootstrap-rationale.md): the stage-zero self-hosting problem, and the plan format gaps behind tsk's task fields.
- [territory-and-nexus.md](domain/territory-and-nexus.md): why territory and nexus are separate concepts rather than fused.
- [personal-and-team-territories.md](domain/personal-and-team-territories.md): analysis, 2026-10-16, of tsk without a nexus, two teams sharing one repo from separate nexuses, and where an actor's own cross-cutting work lives: a personal nexus beside team nexuses, with the open decisions.
- [persistence-and-sync.md](domain/persistence-and-sync.md): the superseded 2026-09-14 custom-ref sync design, kept as a record. ADR 0014 and the Dolt section of ledger-layout.md replace it.
- [mission-briefing-template.md](domain/mission-briefing-template.md): the shape a projection of a mission record will take, as a briefing for humans and agents. Projections are not built yet.
- [session-continuation-design.md](domain/session-continuation-design.md): thread binding, the continuation state store, and the `/start-thread`, `/pause-thread`, `/resume-thread` commands.
- [ledger-layout.md](domain/ledger-layout.md): the Dolt ledger (database location, tables, documents, the transport, push, status, manifest versions, migration of documents and of the transport), the removed files backend, the ledger refs and nexus URL normalisation, the continuation entry format, the external event queue, the local-only files, and what `tsk ledger fetch`, `tsk ledger path` and the session start command do.

## User guide

- [installation.md](user-guide/installation.md): prerequisites, installing and upgrading the `tsk` binary, installing the plugin with `tsk install-plugin claude-cli`, and CI.
- [nexus-quickstart.md](user-guide/nexus-quickstart.md): one page, the commands in order to give a repo a new ledger in a nexus: make the nexus, attach it, register the repo, install the plugin, and what a cloud environment needs.
- [new-nexus-on-a-clean-machine.md](user-guide/new-nexus-on-a-clean-machine.md): step by step, a new nexus, tsk and the plugin on a clean machine, `tsk nexus add`, `list` and `register-repo`, and a repo's ledger held in the nexus.
- [new-cloud-environment.md](user-guide/new-cloud-environment.md): step by step, a Claude cloud environment on claude.ai/code with the `tsk` binary, the plugin and the ledger ready in every session, and the setup script `ops/cloud/setup-environment.sh` that installs `tsk`, `dolt` and `just` with checksums.
- [robot-commit-signing.md](user-guide/robot-commit-signing.md): step by step, a shared GitHub robot account, its email and SSH signing key, and the cloud environment secret, so a robot commit names the robot and shows Verified. Mission M-EXAMPLE-AA.
- [checking-ledger-documents.md](user-guide/checking-ledger-documents.md): run a check, such as a prose lint, on ledger documents when they are written and pushed, with a script of your own in one of four places, including for a repo you do not control.
- [getting-started.md](user-guide/getting-started.md): the `tsk ledger`, `tsk thread`, `tsk events` and `tsk nexus` commands, tests, building, publishing.
- [state-models.md](user-guide/state-models.md): historical. Task and thread state models of the retired daemon design.
- [missions-threads-and-continuation.md](user-guide/missions-threads-and-continuation.md): how tsk's own missions and task data are stored and worked, the `/start-thread`, `/pause-thread` and `/resume-thread` commands, and what the `SessionStart` hook does.

## Decisions and ADRs

Architecture Decision Records capture why significant technical choices were made.

- [decisions.md](adr/decisions.md): index of all Architecture Decision Records.
- [0001-record-architecture-decisions.md](adr/0001-record-architecture-decisions.md): decision to use Architecture Decision Records.
- [0002-client-daemon-cqrs-architecture.md](adr/0002-client-daemon-cqrs-architecture.md): split into client-daemon with CQRS. Partially superseded by 0004.
- [0003-json-rpc-ipc-protocol.md](adr/0003-json-rpc-ipc-protocol.md): JSON-RPC 2.0 chosen for IPC message protocol.
- [0004-unified-tsk-binary.md](adr/0004-unified-tsk-binary.md): merge CLI and TUI into single binary, superseding ADR 0002 structure.
- [0005-tui-state-refresh-via-file-watch.md](adr/0005-tui-state-refresh-via-file-watch.md): initial approach using OS file system watchers. Superseded by 0006.
- [0006-tui-state-refresh-via-daemon-polling.md](adr/0006-tui-state-refresh-via-daemon-polling.md): current approach via daemon polling. File watch unreliable on macOS.
- [0007-event-log-as-source-of-truth.md](adr/0007-event-log-as-source-of-truth.md): NDJSON log holds state. SQLite cache and markdown are projections.
- [0008-bootstrap-data-on-a-detached-branch-not-a-custom-ref.md](adr/0008-bootstrap-data-on-a-detached-branch-not-a-custom-ref.md): why the bootstrap data store moved from a custom git ref to a branch — the Claude Code cloud sandbox proxy blocks writes outside `refs/heads/*`.
- [0009-bootstrap-worktree-outside-the-git-directory.md](adr/0009-bootstrap-worktree-outside-the-git-directory.md): why the bootstrap worktree moved out of `.git/` to an XDG state path, keyed per clone.
- [0010-ledger-stays-a-branch-not-a-directory-on-main.md](adr/0010-ledger-stays-a-branch-not-a-directory-on-main.md): why the ledger stays a separate branch rather than a `.tsk/` directory committed on `main`, and why the fully-external option stays open rather than decided either way.
- [0011-logic-lives-in-the-binary-not-the-plugin.md](adr/0011-logic-lives-in-the-binary-not-the-plugin.md): all harness logic lives in the `tsk` binary. Plugin hooks, skills and scripts call `tsk` and hold only what belongs to the Claude Code harness.
- [0012-retire-tskd-ledgers-are-the-only-shared-state.md](adr/0012-retire-tskd-ledgers-are-the-only-shared-state.md): `tskd` is retired. Git ledgers, located through the nexus, are the only shared state, and the TUI is rebuilt to read them. A local cache index is a deferred extension.
- [0013-tsk-works-in-any-harness-mission-control-stays-separate.md](adr/0013-tsk-works-in-any-harness-mission-control-stays-separate.md): tsk depends on no harness and each harness reaches it through an adapter. Mission Control stays a separate product, and depends on tsk, not the reverse.
- [0014-dolt-is-the-ledger-store-behind-a-storage-seam.md](adr/0014-dolt-is-the-ledger-store-behind-a-storage-seam.md): Dolt is the ledger store, run as an external binary and synced over git on a branch, behind a storage trait that kept the git-file ledger as a backend (decision 2, superseded by ADR 0015). Beads is not adopted. Six options compared.
- [0015-the-files-backend-is-removed.md](adr/0015-the-files-backend-is-removed.md): the files backend is removed in 0.16.0. Tsk is committed to Dolt, v0.15.1 is the last release with the backend, and the `LedgerStore` trait stays with one implementation.
- [0016-a-custom-ref-is-the-default-for-a-new-ledger.md](adr/0016-a-custom-ref-is-the-default-for-a-new-ledger.md): a new ledger uses a custom ref (`refs/tsk/*`), and branches under `refs/heads/*` are an override for a repo used from Claude Code cloud sessions. The setting is read from the nexus, then `.tsk/config.toml`, then discovery. Supersedes the "a branch, not a custom ref" part of ADR 0008 for a new ledger.
- [0017-the-ledger-is-a-dolt-file-remote-carried-by-plain-git.md](adr/0017-the-ledger-is-a-dolt-file-remote-carried-by-plain-git.md): the ledger ref holds a Dolt file remote directory that `tsk` moves with plain `git fetch` and `git push`, so Dolt never starts git. Plain pushes only, a retry loop of 10, growth of about 5 KB per publish, and `tsk ledger migrate-transport` for an existing ledger. Releases: [v0.21.0](releases/v0.21.0.md).
- [0018-a-local-dolt-server-per-ledger-store-behind-a-switch.md](adr/0018-a-local-dolt-server-per-ledger-store-behind-a-switch.md): the SQL of a ledger store goes to a `dolt sql-server` on a Unix socket, one for each store, behind `TSK_DOLT_SERVER` or `[ledger] server` (off by default in 0.23.0, on by default from 0.29.0, with a fallback to `dolt sql`). Own MySQL client with no new crate, replacement of a dead or hung server, idle stop, and why the `dolt` command line sees the store read only while a server runs. Releases: [v0.23.0](releases/v0.23.0.md), [v0.29.0](releases/v0.29.0.md).
- [0019-publish-less-often-by-rule.md](adr/0019-publish-less-often-by-rule.md): a record write never pushes. Records are published at thread start (the claim), thread pause and stop, the end of the session (a best-effort `SessionEnd` hook and the `Stop` hook) and `tsk ledger push`. What counts as a claim, which thread commands stop pushing, and the cost of the rule. Releases: [v0.24.0](releases/v0.24.0.md).
- [0020-publish-in-the-background-with-a-detached-one-shot.md](adr/0020-publish-in-the-background-with-a-detached-one-shot.md): the `Stop` hook publishes in the background and does not ask the agent to push. `tsk ledger push --background`, a detached one-shot child, the push lock, the result file, the warning for a failure, why not a daemon, and the limits. Also the 1800 s default idle stop of the Dolt server. Releases: [v0.25.0](releases/v0.25.0.md).
- [0021-state-is-typed-records-free-text-is-documents.md](adr/0021-state-is-typed-records-free-text-is-documents.md): missions, tasks, decisions, questions and thread state are typed rows written only through `tsk`; intelligence, research and reports are Markdown documents on a second branch, linked by path and role. The index is a query. Documents stay out of Dolt rows.
- [0022-numbers-are-per-mission-and-renumbered-at-push.md](adr/0022-numbers-are-per-mission-and-renumbered-at-push.md): short numbers per mission, minted locally; a publish that merges renumbers the publisher's own colliding rows and prints each change. Releases: [v0.19.0](releases/v0.19.0.md).
- [0023-a-tsk-older-than-the-ledger-updates-itself.md](adr/0023-a-tsk-older-than-the-ledger-updates-itself.md): a command stopped by a newer ledger layout updates tsk and runs again; never from the hook commands; a loop guard and an opt-out. Releases: [v0.18.0](releases/v0.18.0.md).
- [0024-a-thread-is-the-unit-of-continuation.md](adr/0024-a-thread-is-the-unit-of-continuation.md): a thread records where work stopped, names a mission or none, and there is no current mission in the ledger.
- [0025-a-documents-hook-point-and-no-git-hooks-in-the-ledger-worktrees.md](adr/0025-a-documents-hook-point-and-no-git-hooks-in-the-ledger-worktrees.md): `.tsk/hooks/pre-docs-commit` is a generic hook point owned by `tsk`, run on `doc put` and before a push commits, with no dependency on any lint tool; git hooks are off in every git process of the ledger. Releases: [v0.26.1](releases/v0.26.1.md).
- [0026-a-mission-has-an-internal-id-and-a-code.md](adr/0026-a-mission-has-an-internal-id-and-a-code.md): `missions.id` stays the key and becomes the internal ID, `missions.code` is the ID a person types, so a rename changes one cell; a changed primary key does not merge in Dolt, so the upgrade only adds a column. Releases: [v0.30.0](releases/v0.30.0.md).
- [0027-a-mission-prefix-belongs-to-the-ledger.md](adr/0027-a-mission-prefix-belongs-to-the-ledger.md): 3 to 4 capital letters that namespace every mission in a ledger, stored as the manifest key `mission_prefix`, chosen once by an agent, checked against `nexus.json`; a trailing number is only for a part of a parent; `create` and `mv` add the prefix when it is missing. Releases: [v0.31.0](releases/v0.31.0.md).
- [0028-every-change-to-the-ledger-goes-through-the-tsk-binary.md](adr/0028-every-change-to-the-ledger-goes-through-the-tsk-binary.md): every change of state to the ledger goes through a `tsk` command; an agent never edits ledger files or runs `git` or `dolt` against the ledger store, refs or branches, so the backend can change without touching a skill; `tsk ledger fetch|push|status|discard` are valid for an agent; a missing command is a defect in `tsk`.
- [0029-sessions-and-harness-instances-are-named-by-urns.md](adr/0029-sessions-and-harness-instances-are-named-by-urns.md): a session is `urn:tsk:session:<harness>:<id>` and a harness instance is `urn:tsk:instance:<cloud|worktree>:<key>`; the commit trailer is `Agent-Session` with the session URN as its value, in place of `Claude-Session`; the harness names grow, the form does not; a reverse lookup from a session to its instance is a ledger record.
- [0030-an-actor-belongs-to-a-session-and-an-instance-is-the-continuity-key.md](adr/0030-an-actor-belongs-to-a-session-and-an-instance-is-the-continuity-key.md): proposed; an actor (by uid, with a name history) is on a session, never on a harness instance; the instance is infrastructure and the key by which a new session finds its thread; a pause names the session that wrote it; `bindings` becomes `thread_bindings` keyed by `instance`; the continuity route at session start and the no-binding rule.
