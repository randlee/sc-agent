# Phase p architect final review

Architect: arch-at@sc-ai. Reviewed revision: 790c3a5da3db947a7eb3a06be34e20929799ad3a (develop; base 47750b56).
Result: no fix is required in phase p. The phase review (ai-qa) passed at this revision with no new finding, so there is nothing to re-review.

## Findings

61 finding beads: 47 closed, 13 deferred, 1 open.

- Deferred, planned for the hotfix (phase q) wave 1: agt-phase-p.46, .47, .49, .53, .55 (lai) and .56 (tai). Their fix beads are poured with that wave.
- Deferred to the next ordinary phase, under agt-o9676: agt-phase-p.33, .44, .45, .50, .52, .54, .59. `.33` is the only one that is a defect: a `close()` from another thread can write the end of a run while a send is still working. Found by reading, not reproduced. Neither app closes a run while it sends.
- Open: agt-phase-p.65, one missing record id in the phase p plan. Corrected on branch `plan/phase-q`; closes when that branch merges.

## The audit's three notes

1. agt-phase-p.70 said "Fixed". Only the run loader was fixed; four checks were declined. A correction is on the bead.
2. Finding H5 had no bead. It is now agt-phase-p.79, declined: it asked to drop a comment that plan.toml:54 requires.
3. The six findings carried to phase q now have the label `phase-q-carry` and name their track. They have no fix beads yet.

## Removal accounting

22 removal findings in this repository's crates. Estimated, kept, obsolete and pending are the reviewers' estimates; landed is measured with `sc-lint lint line-counts`.

| Crate | Estimated | Landed | Kept | Obsolete | Pending |
| --- | ---: | ---: | ---: | ---: | ---: |
| sc-agent-config | 17 | 0 | 17 | 0 | 0 |
| sc-agent-http | 1 | 0 | 1 | 0 | 0 |
| sc-agent-py | 45 | 25 | 16 | 0 | 0 |
| sc-agent-root | 8 | 0 | 0 | 0 | 8 |
| sc-agent-schema | 5 | 0 | 0 | 0 | 5 |
| sc-agent-sqlite | 10 | 0 | 0 | 0 | 10 |
| sc-agent-types | 317 | 0 | 300 | 0 | 17 |
| sc-decision-runner | 15 | 0 | 6 | 0 | 9 |
| sc-llm | 36 | 0 | 0 | 0 | 36 |
Landed: agt-phase-p.40 (10 lines) and .42 (9 lines) at 8b55e434, which has the same patch as ed37d1aa on the wave branch; the crate went from 974 to 955 lines, and the split between the two is read from the diff. agt-phase-p.64 (6 lines) at 2b205f1e: 994 to 988.
Two removals in plan-anchor (agt-phase-p.70 and .71) are not in the table: they are Python in another repository and were not measured with this tool.

## Crate sizes over the phase

| Crate | 47750b56 | 790c3a5d | Limit |
| --- | ---: | ---: | ---: |
| sc-agent-py | 860 | 988 | 1020 |
| sc-decision-runner | 410 | 455 | 460 |
| sc-agent-root | 809 | 835 | 850 |
| sc-agent-types | 1169 | 1179 | 1180 |
| sc-agent-log | 339 | 344 | 350 |
| sc-agent-config | 541 | 545 | 550 |
| sc-agent-http | 219 | 213 | 220 |
| sc-agent-sqlite | 635 | 636 | 640 |
| sc-agent-schema | 291 | 292 | 300 |
| sc-llm | 185 | 186 | 220 |

The other crates did not change. All crates are inside their limits. sc-agent-types has 1 line left and sc-agent-sqlite 4.

## Not verified here

Live provider calls, the real keychain wait, and Windows and Linux behaviour outside CI.
