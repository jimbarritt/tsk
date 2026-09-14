# Documentation index

Start here to navigate the documentation. An agent with only the repo clone should use this index to find information by topic.

## Top level

- [vision.md](vision.md): thesis behind tsk and the four dimensions of work: Navigation, Delta, Product, Scale.
- [migration-to-global-daemon.md](migration-to-global-daemon.md): migration guide from per-project daemon to global daemon in tsk 1.6+.

## Domain

Core concepts and models that shape tsk's design. Start with ubiquitous language to understand the terminology.

- [ubiquitous-language.md](domain/ubiquitous-language.md): every term tsk uses, with definitions and rejected alternatives.
- [mission-model.md](domain/mission-model.md): why the mission model is structured this way, grounded in military doctrine.
- [territory-and-nexus.md](domain/territory-and-nexus.md): why territory and nexus are separate concepts rather than fused.
- [persistence-and-sync.md](domain/persistence-and-sync.md): state persistence strategy and event log design using custom Rust sync.
- [mission-briefing-template.md](domain/mission-briefing-template.md): rendering format for missions as briefings for humans and agents.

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
