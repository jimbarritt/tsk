# Mission model: rationale

A mission is a record in the ledger, not a Markdown briefing. Its tasks, decisions and
questions are records too. A briefing is a projection: a rendering of the records for a
person or an agent. Term definitions are in
[docs/domain/ubiquitous-language.md](ubiquitous-language.md#mission). This file states the
reasons for the model's structure.

## The central tension: step vs task

- A **step** is a movement on the route, independent of people and mostly of time,
  leaving a trail behind, similar to a log entry. Not adopted as a unit in tsk.
- A **task** is a request to do something (for example: go to the shop and buy
  bread).
- **Threads** belong to the domain of doing.

tsk separates the structural domain of maps, plans, and deltas from the domain of
execution.

## Doctrine reference

Research from US and NATO joint doctrine (JP 1, JP 3-0) informed the mission model.
Levels of war (strategic, operational, tactical) classify actions by which level of
objective they serve, not by any property of the action itself. Terms, in nesting
order:

- **Campaign**: a series of related military operations aimed at a strategic or
  operational objective, within a given time and space.
- **Major operation**: a series of tactical actions coordinated in time and place
  under a common plan and a single commander.
- **Mission**: what an organisation is directed to do, derived through mission
  analysis.
- **Objective**: a decisive and attainable goal toward which every operation is
  directed. A state, not an action, so it is checkable.
- **Task**: a defined action or activity assigned to an individual or organisation,
  imposed by an appropriate authority.
- **Role**: "the broad and enduring purposes for which the Services and the
  combatant commands were established in law" (JP 1). A separate branch, not a level
  in the same chain.
- **Function**: "the broad, general, and enduring role for which an organization is
  designed, equipped, and trained" (JP 1). Also a separate branch. JP 1 warns that
  roles, missions and functions are used interchangeably and that they are
  distinct.

Supporting points adopted in tsk's model:

- A task should be phrased as an objective to meet, not as an activity, so
  progress is measurable. Doctrine's example: "conduct air defence suppression" is
  an activity; "suppress opposing air defence" is an objective.
- A task assigned to a subordinate unit becomes that unit's mission. Mission and
  task are the same object seen from two levels; this is the scale-free property
  tsk's task model relies on.
- Mission analysis separates specified tasks, implied tasks, and the essential task.
  tsk keeps these as flags on entries in one task list, not as separate sections.
- Objectives relate horizontally as well as vertically, through lines of operation
  and lines of effort. tsk's model does not use this.
- **Mission command** (from the German *Auftragstaktik*) issues a commander's
  intent, the purpose and desired end state, rather than a detailed sequence,
  because reality departs from a detailed sequence of actions. This underlies why a
  mission briefing states Purpose and Objective rather than a prescriptive plan.
- Doctrine is advisory, not directive: policy sets objectives, strategy applies ways
  and means, doctrine is codified good practice. tsk's mission model follows this
  posture, prescribing structure, not the work itself.

## Mission categories

Some threads have no operational work: a session kept open to capture ideas, a tidy up
thread that looks for work needing a nudge, a reviewer watching missions for drift, a
mission that distils trends out of mission reports. Every thread has a mission, so each
of those needs one.

A mission is **administrative** or **operational**. Operational missions build or change
the artefacts. Administrative missions keep the work itself in order, which is what the
four examples above do. The category is a column of the mission record, and it
changes neither a mission's structure nor how it is executed.

Missions have no kinds, and objectives have no kinds. Doctrine has no taxonomy of objective kinds, and "attainable" is a quality every objective must have.

The model has these properties:

- An objective is a fixed end point, or a measure that changes over time. Both are
  objectives, and a mission does not declare which it has. A duration is independent
  of either: a measure over time can still run for a fixed period.
- An administrative mission is not blocked by anything and does not sequence.
- A mission with no end point has no DONE, so its status stays `in-progress`.
- Such a mission is closer to a description of an actor than to a unit of work: the
  responsibility it has, and the skills it needs. Doctrine has this as the mission
  essential task list, "a listing of tasks the unit must be able to perform", kept per
  unit and derived from its anticipated missions rather than from any single one.
- Doctrine's nearest terms: UK defence doctrine
  separates **standing commitments**, the enduring non-discretionary tasks, from
  **contingent commitments**, kept at readiness. **Steady-state** is doctrine's term for
  "cumulative day-to-day activities that are outside of major surge operations", which is
  the closest match for the four examples. **Role** and **function** are how doctrine
  names an enduring responsibility without calling it a mission. None of these is adopted
  as a tsk term.
