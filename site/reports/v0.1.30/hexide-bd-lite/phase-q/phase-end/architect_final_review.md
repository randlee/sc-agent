# Phase q architect final review

Architect: arch-at@sc-ai. Reviewed revision: a73fc79831085091335a87a6ad02fcba82f7d382 (integrate/phase-q, PR #780; merge base 839ec0c3).
Apps, reviewed at their final commits but not part of PR #780: judge-jev bee4582 (0.14.4) and plan-anchor 4cb3d421 (0.18.1).
Result: no fix is required, so no further wave. The phase review (ai-qa) passed at this revision with no new finding.

## What was checked

- The product code of the phase was read again at this revision. It matches the wave 1 and wave 2 designs, ADR-SAG-0019 decision 1 and ADR-SAG-0023.
- `crates/`, `Cargo.toml` and `Cargo.lock` are identical to 0c7a088b, the commit of the 0.6.4 prerelease that both apps were tested with.
- No public name, signature or default of 0.6.3 changed. `sc_agent.judging`, `open_results`, `redact_sensitive`, `strict_loads` and `bound_depth` are new.
- The merge into develop has no conflict. The pull request changes 35 files, +1415/-95. The figure in its description, 43 files and -1523, compares with a newer develop that already has the phase reports; merging does not delete them.
- Neither app defines a results table or a copy of the shared verdict rules any more. judge-jev keeps one small redaction fallback for a machine without the wheel.
- One function in plan-anchor is used only by tests: `render_error` in anchor_tuning_contract.py.j2 (4 lines). It stays; that is not worth another release check.

## Findings

36 findings from the waves and pull request reviews: 17 fixed, 19 declined, none open. The calls are in wave-1/architect.json and wave-2/architect.json; agt-phase-q.7 and .8 are on their beads.

Earlier findings this phase was planned to settle:
- Review of both apps (agt-waz8p): the planned ones are closed with their pull requests. 12 are deferred as "no need today" (wave-2.md). Still open: .47 (shared installer, plan follows after the hotfix), .8 (requirements for plan-anchor's unrecorded features, Rand) and .58 (the review report).
- Carried from phase p: agt-phase-p.47, .49 and .56 done; .46, .53 and .55 declined with reasons in wave-1.md.

The closed ones were matched to pull requests through the plan and each task's approval. They were not re-tested one by one here.

## Decisions made during the phase

Rand approved eleven decisions before the start (agt-phase-q.3). arch-at decided these during the phase; Rand can reverse any of them:

1. judge-jev: two error messages now name files that exist (QUESTIONS.ROLES, SCRIPT.INTERNAL). The help text no longer mentions a `--format md` option that no command has.
2. judge-jev `crosscheck` and `implements`: up to 3 requests already sent may finish after any failure, not only after an authentication failure.
3. judge-jev: small wording changes in the errors for malformed JSON, a corrupt stored run, a wrong record IRI and bad installer settings. Error codes and exit codes stay.
4. plan-anchor: the error for a malformed line in two input files also gives the position. Text that is not valid UTF-8 (a lone surrogate) is refused like NaN.
5. Both installers: the file list no longer shows files that this phase deleted. On an upgrade they are listed as removed.
6. ADR-PA-0010: Context and Consequences reworded so that the record passes judge-jev. No obligation changed (agt-phase-q.9).
7. Line limits: q2-pa-speed from +18 to +52, q2-jj-speed from -25 to -6. The limit of q1-judging was also raised, to 360.
8. The new Raptor pin (judge-jev #235) went into this release, after a comparison showed the same index and the same requests.

Open for Rand: agt-phase-q.4, whether to remove plan-anchor's attestation files, which nothing reads.

## Removal accounting

Estimates come from the finding beads.

| Crate | Estimated | Landed | Kept | Obsolete | Pending |
| --- | ---: | ---: | ---: | ---: | ---: |
| judge-jev | 29 | 2 | 26 | 0 | 0 |
| plan-anchor | 8 | 0 | 8 | 0 | 0 |
| sc-agent | 13 | 0 | 13 | 0 | 0 |

Landed is a measured value, so judge-jev adds up to 28. The planned removals of the phase were tasks, not findings, and are in the next table.

## Production code over the phase

| Repo | From | To | Net lines |
| --- | --- | --- | ---: |
| sc-agent | 790c3a5d | a73fc798 | +469 |
| judge-jev | 88a96d3 | bee4582 | -937 |
| plan-anchor | 3841775c | 4cb3d421 | -399 |
| Total | | | -867 |

sc-agent: Rust by sc-lint, Python by git numstat, taken from wave 1; wave 2 changed no crate. Apps: git numstat over the plugin's .py and .py.j2 files, which counts blank lines and comments.

## Not verified here

- CI on a73fc798 was still running when this was written: 7 checks had passed, 4 were running, none had failed. The same files passed 12 of 12 at 2975265f. The merge should wait until every check is done.
- The live run covers macOS arm64 only. Linux and Windows are covered by CI without a provider.
- The architect ran no test suite.
