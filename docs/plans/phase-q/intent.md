# Intent - phase-q (hotfix)

judge-jev and plan-anchor become faster and smaller, share the code they duplicate, and keep their results in one common set of tables. Nothing they do today regresses.

## Request (Rand, 2026-12-26, verbatim)

- "run hecide-bd-reviewers over both products and get them optimized and aligned with no regression"
- "if there is duplicated code are helper methods that should move down, identify them and plan a follow ip wave with sc-agent" and "without compromising current api."
- "Yes, that should be done. Also any serious improvements should be done after we publish all 3 repos in a follow up /hexide-bd-lite hotfix"
- "The run results should should be saved to SQLite for both tools. This centralizes them with common schema for reporting improvements and remove clutter from repos"
- "unused/dead codd rrmoved. diplicates code consolidated."

Rand approved all eleven decisions of this plan on 2026-12-27: "Approved, proceed with /hexide-bd-planning".

## Base

| Repository | Base |
| --- | --- |
| sc-agent | `develop` 790c3a5d, after the 0.6.3 back-merge (PR #768) |
| judge-jev | `develop` 88a96d32, same files as the released 0.13.0 |
| plan-anchor | `develop` 3841775c, same files as the released 0.17.1 |

Integration branch: `integrate/phase-q`. Findings: epic agt-waz8p, read at judge-jev da6a9211 and plan-anchor 973fb13b.

## Done when

- Every public call of `sc-decidr` 0.6.3 still has the same name, signature, defaults and result.
- Each app gives the same output, exit code and stored content as its base on its offline fixtures, apart from the differences Rand approved.
- Both apps' live runs pass on the final commits, and jj-lead approves each app in writing.

The five anchors in `anchors.json` were written by the architect from the words above, after the approval. They are drafts until Rand locks them.

## Not in this phase

A shared installer (agt-waz8p.47), reports over the common tables, importing old run files, and requirements for plan-anchor's unrecorded features (agt-waz8p.8).
