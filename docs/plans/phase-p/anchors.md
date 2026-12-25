# Anchors - phase-p

Constraints captured during planning. Each anchor is a testable statement written by the orchestrator and approved by the user; the user's verbatim words are kept beneath it as provenance. Every anchor is judged at the planning gate and again at the development gate. Edit `anchors.json`, not this file; this file is rendered.

Intent: `docs/plans/phase-p/intent.md`

| ID | Status | Summary | Stated |
| --- | --- | --- | --- |
| ANC-001 | locked | Six sc-decidr wheels in the prerelease | 2026-12-25 |
| ANC-002 | locked | Both suites pass with only the pin changed | 2026-12-25 |
| ANC-003 | locked | Remaining differences cleared in writing | 2026-12-25 |
| ANC-004 | locked | Phase ends in a signed-off prerelease | 2026-12-25 |
| ANC-005 | locked | Small design first, then request lines | 2026-12-25 |
| ANC-006 | locked | Architect principles through the whole stack | 2026-12-25 |
| ANC-007 | locked | Consumer results in versioned tables | 2026-12-25 |

## ANC-001

Anchor: The prerelease must contain an `sc-decidr` wheel, built from the sc-agent workspace, for each of the six platforms that 0.4.1 shipped.

> sc-decidr is the decidr wheel used by judge-jev and plan-anchor. why was it removed from publish list?

Said by Rand Lee, 2026-12-25. Rand confirmed the intent and all seven anchors with "Yes." on 2026-12-25. Status: locked. Version 1.

## ANC-002

Anchor: judge-jev's and plan-anchor's test suites must pass on the first prerelease with no change except the version pin.

> I would not expect public api changes unless they are discussed/cleared w/ consumers.

Said by Rand Lee, 2026-12-25. Rand confirmed the intent and all seven anchors with "Yes." on 2026-12-25. Status: locked. Version 1.

## ANC-003

Anchor: Every public difference from `sc-decidr` 0.4.1 that remains must have written clearance from both consumers before the prerelease is published.

> I would not expect public api changes unless they are discussed/cleared w/ consumers.

Said by Rand Lee, 2026-12-25. Rand confirmed the intent and all seven anchors with "Yes." on 2026-12-25. Status: locked. Version 1.

## ANC-004

Anchor: The phase must end with a published GitHub prerelease that judge-jev and plan-anchor have each approved.

> resulting in a /prerelease that judge-jev and plan-anchor both sign off on

Said by Rand Lee, 2026-12-25. Rand confirmed the intent and all seven anchors with "Yes." on 2026-12-25. Status: locked. Version 1.

## ANC-005

Anchor: A design must be chosen for being small; when it needs more lines than the budget allows, the architect must request the lines instead of changing the design.

> I think BAD decisions were made under the excuse of line budgets instead of keeping the design small and tight and requesting/authorizing line budget where required.

Said by Rand Lee, 2026-12-25. Rand confirmed the intent and all seven anchors with "Yes." on 2026-12-25. Status: locked. Version 1.

## ANC-006

Anchor: The hexide-bd-architect principles must be applied to the design from the two consumers' call sites through the published sc-agent crates.

> I do expect hexide-bd-architect.md principles to be followed through the entire stack from judge-jev/plan-anchor through the crates published by sc-agent

Said by Rand Lee, 2026-12-25. Rand confirmed the intent and all seven anchors with "Yes." on 2026-12-25. Status: locked. Version 1.

## ANC-007

Anchor: Each consumer must store its results in its own versioned tables in the computer's session database, linked to the run that produced them.

> Yes.

Said by Rand Lee, 2026-12-25. 2026-12-25, to the proposal to add this anchor to this phase; Rand had asked "Does the design provide extensible storage for Jev/decidr runs?" Rand confirmed the intent and all seven anchors with "Yes." on 2026-12-25. Same day Rand moved the database to one per computer: "I thought there was one db per computer." Status: locked. Version 1.
