# tsk

Start at [docs/index.md](docs/index.md) to find design docs, domain model, user guide, and ADRs by topic.

## Ledger

The ledger contains missions, tasks, decisions, questions and documents. It is stored outside the code repo, in a ledger home (ADR 0035). The ledger store is a Dolt database. Read and write it only through `tsk` commands.

- `tsk ledger status` prints the store path, the refs in use and what is not pushed.
- `tsk ledger path` prints the store path and has no side effects.
- `tsk ledger fetch` and `tsk ledger push "<message>"` fetch and publish. Never run `dolt` or `git` against the ledger by hand (ADR 0028).
- `tsk ledger discard --yes` drops every local change.
- `tsk ledger doc put|get|list|path` reads and writes documents, which are Markdown files for free text.

Before a first write, run `tsk ledger status` and confirm the ledger is where you expect.

Read state with `tsk mission list`, `tsk task list <id>`, `tsk decision list` and `tsk question list`. Write state with the `tsk mission`, `tsk task`, `tsk decision` and `tsk question` commands. Run `tsk <command> --help` for the syntax, or load the `tsk` skill. This repo keeps no plan file: task and mission state is in the ledger.

Prose uses "ledger store" for the local Dolt database and "code worktree" for a worktree of this repo's code.

## Ledger identifiers

Write no mission ID, task ID, session ID or thread ID in a commit message or a branch name (ADR 0036). Write none in code, tests or documents. Use the test data scheme for examples. `ops/local/check-private-terms.sh` reports a mission ID in a diff or message. In a commit message, it also reports a task ID or an `Agent-Session` line.

## Cloud environment set-up

The setup script of a cloud environment downloads `ops/cloud/setup-environment.sh` from `main` and runs it. Put every set-up step in that file. Do not keep a set-up script in the environment. A step for only some environments is an option of the script: `--use-robot-attribution <robot noreply email>` and `--nexus <nexus url>`.

## Branches

Work on `main`. Commit and push there directly. Do not create a development branch, and do not open a pull request unless asked.

## Shallow clones

The `SessionStart` hook (`ops/local/claude-session-start.sh`) unshallows a shallow clone. Do not remove that step. If `git merge-base` reports two branches as unrelated, run `git rev-parse --is-shallow-repository` before concluding that history was rewritten.

## Run transcripts

Run transcripts are disabled. Do not push session transcripts anywhere.

## Test data

When writing tests, use the following scheme to create test data.

- The mission prefix is `XXX`.
- An independent mission is `M-XXX-EXAMPLE-AA`, `M-XXX-EXAMPLE-AB`, `M-XXX-EXAMPLE-AC` and so on. A test with no prefix uses `M-EXAMPLE-AA` and so on.
- A part of a mission is the ID of its parent and a number: `M-XXX-EXAMPLE-AA-02`.
- Use no name of a real project, repo, person or environment in any test, fixture or example.

## Software English

Write all prose in Software English:
https://github.com/jimbarritt/software-english/blob/main/spec/SPEC.md

Check a document with the `swe:lint-file` skill (or `swe:lint-fix`) and nothing else. Never run `software_english_lint.py` yourself, and never record a verdict by hand.
