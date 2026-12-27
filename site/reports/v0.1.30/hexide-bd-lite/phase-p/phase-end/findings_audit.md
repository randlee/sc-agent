# Phase p findings audit

Pinned: develop 790c3a5d (merge of integrate/phase-p, v0.6.3 release and back-merge). Inventory: `bd list --all -l phase-p -l stage:finding -n 0 --json` = 60 beads (46 closed, 13 deferred, 1 open). Auditor: ai-qa. Read-only.

Landed check: `git merge-base --is-ancestor <sha> 790c3a5d` for every fix SHA; source or doc read at 790c3a5d where the close cited only a design.

## Fixed (finding | fix SHA | landed)
- .30 | 453a7c88 | yes
- .31 | b3d98a0b | yes
- .32 | 453a7c88 | yes
- .37 | 453a7c88 | yes
- .38 | 43c39e31, a58f45d8 | yes
- .40, .42 | ed37d1aa | not an ancestor; landed as 8b55e434 (same patch-id ef59423...) | yes
- .61 | 38f7f053 | yes
- .62 | c7158050 | yes
- .63 | d0b2d983 | yes
- .64 | 2b205f1e | yes
- .67 | ddd7898b | yes
- .68 | 3cab8d81 | yes
- .76 | 27aa9927 | yes
- .66 | PR #757 body (no commit) | n/a, mapping checked earlier
- .70, .71 | plan-anchor #187 6938e55b | plan-anchor #187 is MERGED (2026-12-27T06:04Z); not checked in plan-anchor develop

Closed "fixed in the wave 1 design / prototype 0bac554d" (not an ancestor, so I read the source at 790c3a5d):
- .6 sc-lint.toml sc-agent-py = 1020 | yes
- .7 no `global_folder` in crates/sc-agent-py/src | yes
- .8 `unended()` / `sc_agent.run_ended` in decidr.rs | yes
- .9 refusal goes through `fail(...)` (decidr.rs:603) | yes
- .10 cache.md says module-level send/send_batch are uncached unless cache=True | yes
- .11 prerelease.md:60 `sc_agent.decidr.TYPESAFE` | yes
- .13 wave-1.md p1-release Records has ADR-SAG-0023, ADR-SAG-0020, REQ-SAG-0815 | yes
Plan findings, doc fixes read at 790c3a5d:
- .17 ADR-SAG-0019 has the ended-Run text; decision .27 closed, Rand approved | yes
- .18 intent.md:24 | yes. .19/.20 wave-1.md:166-174 | yes. .21 wave-1.md:164 | yes. .22 wave-2.md:30 | yes.
- .23 wave-1.md:65 | yes. .24 record lists present in wave-1.md, wave-2.md and plan.toml | presence checked, completeness not re-derived. .25 PR #754 body has the table | yes (MERGED).
- .26 REQ-SAG-0815 MUST for loopback (line 23) | yes

## Rejected (finding | rejected | reason)
- .12, .34, .35, .36, .39, .41, .43, .48, .51, .57, .58, .69 | rejected | each has a close reason beginning "declined:" with a source or authority citation. I re-checked .34 (no request_cap in the wheel python tree at 790c3a5d) and .69 (anchor_store.py.j2:114 filters canceled; arch-at ruled it).

## Not closed (unresolved)
Deferred by triage decision, no fix, no rejection, no close reason, and no phase q bead tracks them yet:
.33, .44, .45, .46, .47, .49, .50, .52, .53, .54, .55, .56, .59
Open: .65 (wave-2.md Records line omits ADR-SAG-0005; doc only).

## Notes
- .70's close reason says "Fixed". arch-at (ATM 01MAS3KA7529CZRZ4BHGNASDMA) declined the four remaining summary-shape checks; only the loader part was fixed. The reason overstates; the bead is otherwise accounted for.
- The wave 1 quality reviewer refs run H1 to H6 but beads exist for H1-H4 and H6 only; no bead for H5. I do not have the screening reason for H5 in my record; it was dropped before filing, not closed.
