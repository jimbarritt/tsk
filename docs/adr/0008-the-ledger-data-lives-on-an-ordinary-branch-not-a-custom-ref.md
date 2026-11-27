# 8. The ledger data lives on an ordinary branch, not a custom git ref

Date: 2026-09-15

## Status

Accepted.

## Context

A custom git ref (`refs/tsk/...`) keeps ledger data out of `git branch -a`, out of a plain clone's branch list and out of GitHub's PR-target dropdown. An agent reads and writes it in a fixed, detached `git worktree`, and fetches and pushes the ref with plain git commands.

A push of that ref from a Claude Code cloud session (`claude.ai/code`) fails:

```
error: RPC failed; HTTP 403 curl 22 The requested URL returned error: 403
```

- `git push origin --delete <branch>` also returns HTTP 403. Any ref deletion, and any update to a ref outside `refs/heads/*`, fails. Creating a ref under `refs/heads/*` and an ordinary branch push both succeed.
- A direct call to the GitHub REST API (`POST /repos/{owner}/{repo}/git/refs`) returns `{"message":"Write access to this GitHub API path is not permitted through this proxy."}`. The proxy of the cloud sandbox rejects the write before GitHub's permission model is consulted, so no GitHub App permission changes the result.

## Decision

Ledger data can live on an ordinary branch under `refs/heads/*`, which the cloud sandbox pushes, updates and fetches with plain git commands. ADR 0016 sets which mode a ledger uses.

- The branch is materialised at a fixed, well-known worktree path, created with `git worktree add --detach` and refreshed in place with `git reset --hard`.
- The branch is never checked out in the main working copy.
- Every git command that tsk runs names the ref in full.

## Consequences

- The branch appears in `git branch -a`, comes down with a plain `git clone`, and appears in GitHub's branch list and PR-target dropdown. Isolation from development branches rests on naming, and on tooling that reads and writes the branch only in the fixed worktree.
- Git resolves an unqualified name against `refs/<name>` before `refs/heads/<name>`. When a custom ref and a branch share a short name, an unqualified fetch exits 0 and returns the custom ref with no error. A command that names the ref in full is not affected.
- From a Claude Code cloud session, git state can only be written to `refs/heads/*`. A custom ref namespace cannot be written by plain `git push`, by the GitHub REST API called directly, or by the GitHub MCP connector, which exposes branch, pull request and file operations only. A local Claude Code session does not route git through this proxy, and may not have the restriction. That was not tested.
