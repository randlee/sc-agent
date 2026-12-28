# Phase q, wave 2: both apps on the shared code

ai-lead assigns plan-anchor's developers, jj-lead judge-jev's, and jj-lead signs for both apps. arch-at is the architect of all three repositories (Rand, 2026-12-26). The two apps run in parallel. Branch in every repository: `wave/phase-q-2`, cut from the app's `wave/phase-q-1`.

## q2-jj-adopt

Records: ADR-SAG-0019, ADR-SAG-0023, REQ-SAG-0018

Findings agt-waz8p.5 .45 .50 .51 as far as they concern judge-jev, and the common tables.

- Delete `answer_choice`, `role_answers`, `decide` and `build_state`; import them from `sc_agent.judging`. Delete `strict_loads`, `bound_depth` and `redact_sensitive`; use the client's.
- `jev_errors` must import without the wheel, so `--help` and the DEPENDENCY.SC_DECIDR error keep working with no wheel or an old one: it imports the client's `redact_sensitive` when first used, and falls back to TYPESAFE_API_KEY and bearer tokens.
- `decode_json` unwraps the client's record and keeps its INPUT.MALFORMED text. The input limit of 500 and the output limit of 100 stay two numbers.
- `jev_store`: delete the three tables and the insert and read SQL. `open_tables` calls `decidr_client.open_results("judge_jev_")`; `insert_result` and `insert_run` keep their signatures and call `sc_agent.judging`; `read_run` calls `read_runs(..., run_id=...)` and joins the session answers as today. An error with the id `log.sqlite_value` becomes INPUT.RUN_MISMATCH.
- The id of another tool's run must give what it gives today (INPUT.RUN_COMMAND, or INPUT.RUN_FAILED when that run has the same command name). `read_runs` returns only judge-jev's runs, so when it returns none, `read_run` asks `SELECT mode FROM runs WHERE run_id = ?`: a row gives `{command: mode, status: None, summary: None, results: []}`, no row gives INPUT.RUN_MISSING. Test all three cases.
- One test opens a database that release 0.13.0 wrote and reads the same runs back.
- The minimum sc-decidr version becomes 0.6.4. The CHANGELOG says that an install on 0.13.0 does not see runs written by the new version. The records are those approved on 2026-12-27, landed by jj-lead before this bead merges.

Budget: 250 lines removed and 45 added estimated (-205), -175 allowed.

## q2-jj-speed

Records: ADR-SAG-0019

Findings agt-waz8p.24 .25 .26 .28 .33. It edits the same script as q2-jj-adopt, so it follows it.

- .24: quality and compare-definition raise their worker count to 4 (they already send batches; the two arms of a comparison stay one after the other). crosscheck and implements move from `call_result` to `call_batch_results`, with `cache=` as today.
- .26: the Raptor index is read once per command. .25: implements runs its preflight once. .28: each wave is composed once.
- .33: the report renders its entries without starting one sc-compose process per entry.

Rules for batches (both apps):

- The same requests are sent. Stored rows are in input order; lines streamed today stay in completion order; each result keeps its own session id.
- After an auth failure nothing new starts, and up to 3 requests already in flight may finish (approved). The error reported is AUTH.CREDENTIALS from the request that failed, not from a cancelled one.
- Tests drive replies by hand, never by time.
- Speed is measured as requests in flight, processes started and files read; and once as wall time in the live run.

Budget: 40 lines removed and 10 added estimated (-30), -25 allowed.

## q2-pa-adopt

Records: ADR-SAG-0019, ADR-SAG-0023, REQ-SAG-0018

Findings agt-waz8p.5 .7 .45 .50 .51 .52 as far as they concern plan-anchor, the common tables, and four record texts.

- Delete `answer_choice`, `role_answers`, `decide`, `build_state` and `redact_sensitive`; use the shared ones. min_confidence keeps its rounding to 3 places in result lines.
- Input files and request lines are read with the client's `strict_loads`: NaN and over-deep JSON become INPUT.MALFORMED (approved). Output goes through `bound_depth`.
- `anchor_store`: delete the three tables and the insert and read SQL. `open_tables` calls `decidr_client.open_results("plan_anchor_")`; `insert_run` keeps its signature and passes the whole run to `judging.insert_run` in one transaction; `load_runs` calls `read_runs` and leaves out unfinished and canceled runs, as today. A damaged stored row is a typed error (.52).
- Tests pin that only the roles first, confirm and triage are written, now that the table does not check it, and that the latest finished run still wins in coverage and the change report. One test opens a database that release 0.17.1 wrote.
- Stored errors and details pass through `redact_sensitive`, as judge-jev's do. Nothing changes unless a secret was in them.
- The minimum sc-decidr version becomes 0.6.4; the CHANGELOG says that older installs do not see new runs.
- Records: the approved texts of REQ-PA-0010, REQ-PA-0013, REQ-PA-0089 and ADR-PA-0017 (records.md), and in ADR-PA-0010 "every query has a row" becomes "every answered query has a row". Each is Raptor-compatible and passes judge-jev's quality check with live Jev (approved). If one fails, send both texts to arch-at; never change what a record requires.

Budget: 215 lines removed and 65 added estimated (-150), -125 allowed.

## q2-pa-speed

Records: ADR-SAG-0019

Finding agt-waz8p.3. It edits the same script as q2-pa-adopt, so it follows it.

- judge, check-fixtures, dedupe and rubric send through `call_batch_results`: first all first questions; then, with `cache=False`, the confirmations of answers near the threshold; then the triage questions.
- The rules for batches in q2-jj-speed apply.
- `test_credential_and_validation_errors_are_not_retried` (near test_jev_judge.py:1691) expects exactly one request after a 401. It becomes: nothing starts after the failure is seen, and at most 3 others finish. The assertions in test_rubric_inputs.py:64-66 and test_jev_judge.py:1117-1118 stay.

Budget: 15 lines added estimated, 18 allowed.

## q2-signoff

Records: ADR-SAG-0017

1. Every fix that changes the wheel has landed; if one did after q1-prerelease, publish a new GitHub prerelease first.
2. Compare the saved output, exit codes and stored rows of every changed command with the final commits. They are equal except for the approved differences below.
3. Both apps' CI passes on Linux, macOS and Windows on that wheel.
4. ai-lead runs the live sign-off script on the final commits: judge-jev 13 of 13, plan-anchor 4 of 4.
5. jj-lead approves each app in writing.

The apps' pull requests merge to their `develop` in the release bead, after the phase-end review.

## Differences Rand approved (2026-12-27)

| Difference | Bead |
| --- | --- |
| After an auth failure, up to 3 requests in flight may finish in the commands that now send 4 at a time | q2-jj-speed, q2-pa-speed |
| judge-jev refuses `..` in `reports_dir`; plan-anchor refuses NaN and over-deep JSON; prerelease wheels below the minimum are refused | q1-jj-install, q2-pa-adopt |
| `shape` loses `--max-code-lines` and "size after code reduction" | q1-pa-scripts |
| An install on 0.13.0 or 0.17.x does not see runs written by an upgraded one | q1-judging |
| Results go to the common tables; run triples leave judge-jev's records; "every answered query has a row" | records.md |

## No regression

No test is deleted unless its code is deleted too or another test covers the behaviour, shown in the pull request. Anything else that changes output, an exit code or a stored row goes to arch-at before it is built.

## Not in this phase

- agt-waz8p.4 needed no work. .8 (requirements for about 1500 lines of plan-anchor features) is an owner question without hurry.
- .47, one shared installer: arch-at brings a separate small plan after the hotfix.
- No need today: .21 .22 .23 .40 .41 .42. Minor, neither dead nor duplicate, or visible: .14 .16 .20 .31 .35 .36.
