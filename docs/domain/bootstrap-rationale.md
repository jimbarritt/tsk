# Bootstrap rationale

Status: settled. The domain model is in
[domain-model-overview.md](domain-model-overview.md) and
[mission-model.md](mission-model.md).

## Gaps in the existing plan format

Source: the plan format that tsk replaced. Recorded because these gaps are
the reason for tsk's task and mission fields.

1. No acceptance criteria field: a task is a TODO marker plus a description, so
   done is a judgement, not a check. Resolved in tsk's model by the objective
   field itself, which is a checkable state on every task, not a new field.
2. No permitted-files constraint. Expected: that is the harness domain, not the plan
   format's.
3. Blockers are a plan-level field, not a per-task one. A queue needs per-task
   dependencies to select an unblocked item.
4. Status values are `TODO`, `IN PROGRESS`, `DONE`. There is no `BLOCKED`, and
   nothing for claimed-by-an-agent.
5. Tasks have no stable identifier; numbering restarts per Delta. Concurrent
   agents need stable addressing.
6. `What's Next` has a single pointer: a single-worker design. A parallel queue
   needs a set of claimable items.
