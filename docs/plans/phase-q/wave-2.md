# Phase q, wave 2: judge-jev and plan-anchor

## Work

ai-lead and jj-lead coordinate this wave and assign its developers; jj-lead signs for both apps (Rand, 2026-12-26). The architect of sc-agent decides only what the apps get from sc-agent (wave 1). The app work below is the proposal both teams reviewed. The two apps can be done in parallel.

Each app first adopts wave 1 and deletes its own copies.

**Speed**

| App | Change | Findings |
|---|---|---|
| judge-jev | 4 requests at a time: quality and compare-definition already use `call_batch_results`, so only their worker count changes (the two arms of a comparison stay one after the other); crosscheck and implements move from `call_result` to it | .24 |
| judge-jev | read the Raptor index once per command; run the implements preflight once; compose each wave once | .26 .25 .28 |
| judge-jev | report: no sc-compose process per entry | .33 |
| plan-anchor | judge, check-fixtures, dedupe, rubric send through `call_batch_results` | .3 |
| plan-anchor | change report and bead-batch: one tracker or git call for many items, parse `issues.jsonl` once | .6 |

**Hardening one app has and the other lacks**

| App | Change | Findings |
|---|---|---|
| judge-jev | refuse `..` in `reports_dir`; time limit on git in the consent path; refuse pre-release wheels below the floor, one version range, with a test that the static script metadata agrees and `install_sc_decidr_ci.py` still reads it | .48 .49 .54 |
| judge-jev | CI enforces the VERSION rule | .57 |
| plan-anchor | check every sc-compose stage; typed error for bad stored rows; unique temporary file name | .55 .52 .15 |
| plan-anchor | offline guard requires a temporary SC_AGENT_HOME; site build works on Windows | .53 .56 |

**Less code**

| App | Change | Findings |
|---|---|---|
| judge-jev | delete only the old-hash manifest, its generator and the code and planted-hash tests that serve them. Recovery of an install without a lock file, locked upgrades, backups and retirement stay, with their tests. Saving below -360; logik recounts | .43 |
| judge-jev | delete the unused ports and run triples, after Rand approves the changed texts of ADR-JEV-0006, 0007 and 0008 and docs/cli.md:369. `record_iri` is live (jev_judge:121, :1288): it moves first and stays. Saving slightly below -489 | .27 |
| judge-jev | one copy of record selection, answer dispatch, tree rules, record text, argument parser, defaults and cancel check; drop re-checks of what the wheel guarantees and references to things that do not exist | .29 .30 .32 .34 .37 .38 .39 .46 |
| plan-anchor | delete attestation writing, which nothing calls or reads, with its schema and doc lines (about -105) | .1 |
| plan-anchor | one copy of answers lookup, choice rule, argument parser, git top level, model map, drift format and record statements; drop unused arguments | .9 .10 .11 .12 .13 .17 .18 .19 |
| both | the installer uses the app's settings script instead of repeating it (about -185, -180) | .44 |

## Differences that need Rand's yes

Open on 2026-12-26. Without a yes, the item is not built and today's behaviour stays.

| Difference | Findings |
|---|---|
| After an auth failure, up to 3 requests already in flight may finish, in the commands that now send 4 at a time | .24 .3 |
| judge-jev refuses `..` in `reports_dir`; plan-anchor refuses NaN and over-deep JSON; both refuse prerelease wheels below the minimum version | .48 .50 .54 |
| plan-anchor's `shape` loses `--max-code-lines` and the "size after code reduction" figure (75 lines) | .2 |
| An install still on 0.13.0 / 0.17.0 does not see runs written by an upgraded one | wave 1 copy |
| Record texts in records.md, and in ADR-PA-0010 "every query has a row" becomes "every answered query has a row" | .27, wave 1 |

## No regression

1. Before wave 2, each app saves the output of every changed command on its offline fixtures; after it, output, exit codes and stored rows are the same, apart from the differences above that Rand approved.
2. Batch change: same requests; stored rows in input order; lines that are streamed today stay in completion order; `cache=` as today, each session id with its own result. After an auth failure nothing new is started; at most 3 requests already in flight may still finish (today: none). Tests drive this with controlled replies, never with timing. plan-anchor `test_credential_and_validation_errors_are_not_retried` (near test_jev_judge.py:1691) expects exactly one request after a 401; if Rand accepts the first difference above it becomes: nothing starts after the failure is seen, at most 3 others finish. The assertions in test_rubric_inputs.py:64-66 and test_jev_judge.py:1117-1118 stay as they are.
3. Speed is measured as number of requests in flight and number of processes and file reads, and once as wall time in the live run.
4. No test is deleted unless its code is deleted too or another test covers the behaviour, shown in the PR.
5. Final: the live run (13 of 13, 4 of 4) on the final commits, jj-quality and ai-qa review, jj-lead's written approval per app.

## Limits on single findings (from the judge-jev team's check)

- `redact_sensitive`: `jev_errors` imports only the standard library, so `--help` and the typed DEPENDENCY.SC_DECIDR error work without the wheel. They must keep working: import the shared function lazily, with the TYPESAFE_API_KEY and bearer masking as fallback. It reads provider names only and never resolves a key.
- `strict_loads`: `decode_json` unwraps the envelope and keeps its INPUT.MALFORMED text. Input depth limit 500 and output depth limit 100 stay two numbers.
- `answer_choice`: typed answers only; pin the exact noul outputs of both apps (plan-anchor casts to float, judge-jev doesn't) and add no rounding.
- .30: `--anchors` stays accepted, because it is documented; only unreachable code goes.
- .34: a guard goes only where the wheel's guarantee is shown and no injected provider reaches it. Otherwise it stays.
- .46: the cancel checks differ (one also knows a `decision.cancelled:` prefix). Pin both first; merge only if every case gives the same result.
- .44: reuse the packaged settings source, never a possibly edited installed copy; never copy a parent folder's consent into the destination.
- Auth failure with 4 workers: report AUTH.CREDENTIALS from the request that failed, not the first cancelled one. Test with controlled completions.
- test_jev_batch.py:480 waits on a clock (`released.wait(60)`). It is redesigned to deliver completions by hand, with its assertions kept.
- Both apps' minimum sc-decidr version rises to the first wheel that has wave 1.

## Limits on single findings (from runt's check)

- .6: `br` children return full items; don't assume `bd children` does. Compare real tracker output field by field and keep the per-item read where a field is missing.
- .15: a unique temporary name stops two writers sharing one half-written file. It does not stop one overwriting the other's change; the PR must not claim that.
- .1: this is a removal users could notice, not a behaviour-preserving change. The runner contract, delegation and catalog references change with it, and the CHANGELOG names it.
- .18: no new stored field; the trace format stays as it is.
- .53: preventive; no leak was seen.
- .9: the copies differ on an empty entry (one falls back to `*`, one doesn't) and on lists. Pin both in tests first; share only the common part and keep each caller's rule. If that saves no lines, leave it.
- .10 keeps the RUBRIC.QUESTIONS message; .11 keeps the literal field_a, field_b and field; .12 keeps the subparser class and CLI envelopes.
- .13: change_report keeps its own lookup (injected runner, stderr in GIT.BASELINE); the other two become one.
- .19: one definition of the allowed values only; all checks and messages in `drift_problems` stay.

## Not in this phase

- .4 needs no work: PR #189 changes ADR-PA-0017 to say the result row holds the attempts, as the code does.
- Owner questions, no hurry: requirements for trace, cleanup, dedupe and change report (.8, about 1500 lines).
- One shared installer (.47, about 750 common lines): needs its own small plan, because the installers run before any package of ours is installed. arch-at brings a proposal after the hotfix.
- No need today: second provider, third tracker, new stored field, new mode (.21 .22 .23 .40 .41 .42).
- Minor, neither dead nor duplicate, or visible: .7 .14 .16 .20 .31 .35 .36; fixed only where the hotfix already edits those lines.
