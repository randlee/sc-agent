# Phase q findings audit (ai-qa, quality-mgr)

Pinned: sc-agent `integrate/phase-q` a73fc79831085091335a87a6ad02fcba82f7d382. App fixes are pinned to each app's `wave/phase-q-2` (judge-jev bee4582 and later, plan-anchor 4cb3d421); the apps merge to their develop in the release bead, so "landed" means on that branch.
Inventory: `bd list --all -l phase-q -l stage:finding -n 0` = 38 findings (agt-phase-q.7, .8, .10-.34; agt-waz8p.59-.66, .68-.70). Other open phase beads (.1 release, .2, .4, .6, stack) are work or decisions, not findings. Unresolved: none.

## sc-agent plan (landed in integrate/phase-q a73fc798 by ancestry)
agt-waz8p.59 | 73790577 | landed yes
agt-waz8p.60 | 73790577 | landed yes
agt-waz8p.61 | 73790577 | landed yes
agt-waz8p.62 | 73790577 | landed yes
agt-waz8p.63 | 73790577 | landed yes
agt-waz8p.64 | 73790577 | landed yes
agt-waz8p.65 | 73790577 | landed yes
agt-waz8p.66 | rejected | roles are literals in each app's code and plan-anchor's tests pin the three it writes
agt-waz8p.68 | 45e78501 | landed yes
agt-waz8p.69 | rejected | every phase plan numbers its anchors from ANC-001; anchors.md now says per phase
agt-waz8p.70 | 45e78501 | landed yes

## sc-agent wave 1 (hexide reviewer)
agt-phase-q.10 | rejected | design asks names read once per process
agt-phase-q.11 | rejected | changes the wheel for no result; new prerelease and paid live run
agt-phase-q.12 | rejected | same reason
agt-phase-q.13 | rejected | same reason

## judge-jev (on origin/wave/phase-q-2)
agt-phase-q.14 | 77483b6 (#236) | landed yes
agt-phase-q.19 | 77483b6 (#236) | landed yes
agt-phase-q.17 | 8c84c58 (#232) | landed yes
agt-phase-q.31 | bee4582 (#237, fd5a40d) | landed yes
agt-phase-q.32 | bee4582 (#237, fd5a40d) | landed yes
agt-phase-q.34 | bee4582 (#237, fd5a40d) | landed yes
agt-phase-q.15 | rejected | does what plan_anchor_settings does, as designed
agt-phase-q.16 | rejected | settled on agt-waz8p.37 option C
agt-phase-q.18 | rejected | about 2 lines saved, not worth another change
agt-phase-q.33 | rejected | rests on an old generated client; the 0.6.4 client turns KeyboardInterrupt into a canceled result (checked in consumer.py.j2 call_batch_results)

## plan-anchor (on origin/wave/phase-q-2)
agt-phase-q.7 | 1da4e26 | landed yes
agt-phase-q.8 | 1da4e26 | landed yes
agt-phase-q.20 | f0eeb6c | landed yes
agt-phase-q.21 | f0eeb6c | landed yes
agt-phase-q.22 | f0eeb6c | landed yes
agt-phase-q.25 | f0eeb6c | landed yes
agt-phase-q.26 | ea65ad6 (#197) | landed yes
agt-phase-q.27 | ea65ad6 (#197) | landed yes
agt-phase-q.28 | ea65ad6 (#197) | landed yes
agt-phase-q.29 | ea65ad6 (#197; superseded by .30, same final code) | landed yes
agt-phase-q.30 | ea65ad6 (#197) | landed yes
agt-phase-q.23 | rejected | form ruled in the review of #195
agt-phase-q.24 | rejected | tests pin the texts; the shared installer (agt-waz8p.47) replaces it

## Evidence
- Ancestry: `git branch -r --contains` for each app SHA shows origin/wave/phase-q-2; `merge-base --is-ancestor` for 73790577 and 45e78501 in a73fc798.
- #237 check (ai-lead asked for it here): the new tests fail on 77483b68 (A-1: 0.6.4.dev1, 0.6.4.rc1, 0.6.4-rc1 accepted; A-2: 4 duplicated-item cases) and pass on bee4582; B-1 (test_013) is test-only and passes on both, as it must.
- Source at plan-anchor 4cb3d421: BatchRun present, no weakref, similar_anchors has no quote parameter, show_many batch read only under the br branch, model_answered takes the last model; full suites 759 OK on br and bd.

## Not verified
- The merits of the rejection reasons, which I accepted as recorded (only .33 was spot-checked).
- That each fix behaves as its bead says beyond the tests above; .7/.8/.20-.25 rest on my earlier PR reviews.
- Fixes on the apps' develop branches (not merged yet).
