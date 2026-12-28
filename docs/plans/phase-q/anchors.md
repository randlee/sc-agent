# Anchors - phase-q

Draft constraints written by the architect from Rand's words, which are kept beneath each one. Every phase numbers its anchors from ANC-001. The ids here belong to phase q and are cited together with this file; the ANC ids in ADR-SAG-0023 are those of phase m (`docs/plans/phase-m/anchors.md`). Edit `anchors.json`, not this file.

Intent: `docs/plans/phase-q/intent.md`

| ID | Status | Summary |
| --- | --- | --- |
| ANC-001 | draft | No public change in the wheel |
| ANC-002 | draft | No regression in either app |
| ANC-003 | draft | One common result schema |
| ANC-004 | draft | Dead and duplicate code gone |
| ANC-005 | draft | Shared helpers live in sc-agent |

## ANC-001

Anchor: Every public name, signature, default and result of `sc-decidr` 0.6.3 must stay the same in 0.6.4.

> without compromising current api.

Said by Rand Lee, 2026-12-26. Architect's reading of the request; Rand approved the plan's eleven decisions on 2026-12-27, not this wording.

## ANC-002

Anchor: Output, exit codes and stored rows of both apps must equal those of their releases before the phase, except for the differences listed in wave-2.md as approved.

> run hecide-bd-reviewers over both products and get them optimized and aligned with no regression

Said by Rand Lee, 2026-12-26. Architect's reading of the request; Rand approved the plan's eleven decisions on 2026-12-27, not this wording.

## ANC-003

Anchor: Both apps must write their results to one common set of tables in the session database, with one schema.

> The run results should should be saved to SQLite for both tools. This centralizes them with common schema for reporting improvements and remove clutter from repos

Said by Rand Lee, 2026-12-26. Architect's reading of the request; Rand approved the plan's eleven decisions on 2026-12-27, not this wording.

## ANC-004

Anchor: Code that nothing uses must be deleted, and code that exists twice must be reduced to one copy.

> unused/dead codd rrmoved. diplicates code consolidated.

Said by Rand Lee, 2026-12-26. Architect's reading of the request; Rand approved the plan's eleven decisions on 2026-12-27, not this wording.

## ANC-005

Anchor: Helper code that both apps duplicate must move down into sc-agent.

> if there is duplicated code are helper methods that should move down, identify them and plan a follow ip wave with sc-agent

Said by Rand Lee, 2026-12-26. Architect's reading of the request; Rand approved the plan's eleven decisions on 2026-12-27, not this wording.
