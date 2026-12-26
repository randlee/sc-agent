# Intent - phase-p

Rand confirmed this intent, the seven anchors and five decisions on 2026-12-25: "Yes." The decisions: one session database shared by all worktrees (later the same day: one per computer); old result files stay out of the database for now; a key may be sent to an address on the same machine (REQ-SAG-0815 changes); the `sc-agent-py` line limit rises from 900 to 965 for wave 1 (later the same day: 1005, and `sc-decision-runner` from 410 to 460); Rand attends one live run per consumer at sign-off.

Storage, 2026-12-25: the database is the working store, one per computer at `~/.sc-agent/sessions.sqlite3`. Rand: "I have no cross phase or cross repo analysis available" and "the only difference if fike path". Rand on durability: "When we upgrade to sc-runtime, we can sync to Postgres/sql". So this phase builds no export, import or backup. Neither consumer writes JSON or JSONL result files after wave 2 (phase-m ANC-031: "I want all the 'results' from plan-anchor, judge-jev or any other app to save data to SQLite."). Files already committed are left alone.

Phase p gives judge-jev and plan-anchor their `sc-decidr` wheel back. Both have been stuck on 0.4.1 since 2026-11-26, because later releases renamed the wheel and removed the calls they use. The phase ends when both teams have signed off on a prerelease.

Rand asked for it on 2026-12-25: "I want a plan put together to get this restored resulting in a /prerelease that judge-jev and plan-anchor both sign off on."

- Same wheel: `sc-decidr` is built from sc-agent again and is the decidr wheel for these two consumers.
- Same calls: code written for 0.4.1 runs on the new wheel. The newer `Run` API stays as an addition.
- No silent changes: a public difference from 0.4.1 is either restored or cleared with both consumers before the prerelease.
- Real sign-off: each consumer passes its own CI on the prerelease, completes one live run that Rand attends, and is approved in writing. jj-lead signs for both consumers. Rand also makes one real judge-jev call on the first prerelease. (Rand, 2026-12-25: "yes to all".)

## Preliminary plan

Wave 1, restore: publish `sc-decidr` again with 0.4.1's module-level `send`, `send_batch`, `Cancel` and logging calls (native, and not cached unless the caller passes `cache`), 0.4.1's consumer template, type stubs, wheel tests and release metadata. Failures while closing a call, closing a `Run` or writing the log are returned. The `decidr` command that judge-jev's walking-decidr-trees skill uses is checked against a local server. The session database moves from the checkout to `~/.sc-agent/sessions.sqlite3`. A first prerelease unblocks both consumers.

Wave 2, thin the client, following the consumers' approved records (ADR-JEV-0001, ADR-JEV-0007, ADR-PA-0017, REQ-PA-0013, REQ-PA-0076):

- Each command that sends opens one `Run` under its own tool name and mode. Dry runs, fixture runs and reports open none. Cancelling a command stops it.
- Deliberate repeats never use the reply cache: judge-jev's `implements`, `quality --no-cache` and `batch --repeat`; plan-anchor's confirmation, rubric, repeat and tournament requests.
- The session database holds requests and answers. Each consumer's own versioned tables hold what it derived: the verdict, tree or question-set version, path, threshold and errors, with the repo and phase on every row. One verdict can link to several requests, or to none.
- Result lines carry the real `run_id` and `session_id`.
- Both consumers stop writing run and result files; their tables are the only record. Every command that reads those files today (reports, coverage, diffs, rescoring, judge-jev's gate and fix workflow) reads the tables instead. Old logs and run files are not imported, and no reader for them is kept (phase-m ANC-002, Rand: "We need to read what we are writing, no back compat until SQLite 1.0"); they stay on disk for the release that wrote them. Command output on stdout is not a result file and stays. This changes the consumers' records that require run files, such as REQ-PA-0013.
- `Run` and the consumer tables use the same database.
- Consumer tables are ready for a later sync: rows are append-only and keyed by `run_id` and `session_id` (ULIDs), never by a number that is only unique in one file.
- Logic the crates or wheel already have is deleted from the client template. Verdict and tree logic stays in the consumers; it does not move into the crates. Consumers render the client at install and stop committing a copy.
- The core session tables do not change in this phase.

A second prerelease is the one both consumers sign off on.

Phase-m's locked anchors still bind, read with Rand's decisions of 2026-12-25:

- phase-m ANC-023 and ANC-031 say "the repository's SQLite database". It is now the computer's one database.
- phase-m ANC-034 (a key goes only to its own provider) stands. The one exception is an address on the same machine (REQ-SAG-0815).
- phase-m ANC-025 (what `sc-agent-schema` holds): `SESSION_DB_FILE` replaces the constant `SESSION_DB_PATH` where it already is; nothing new is added to that crate.
- phase-m ANC-028 (the cache key is the request hash and the model): the lookup now also matches the provider, because one model can be served by several (Rand, 2026-12-25). The hash itself does not change.
- phase-m ANC-010 (no copied logic): what both consumers need goes in the shared template or the wheel. Each consumer's own test of its install is one assertion: only the rendered client imports `sc_agent`, or the rendered client equals the installed wheel's template.
- phase-m ANC-016: the generated client opens the wheel's default Logger (ADR-SAG-0021). The consumers' scripts pass no Logger of their own; only their tests do.

Not in this phase: publishing to PyPI, a `sc-agent-py` package, the agent SDK, and launching CLI harnesses.

## Anchors

| ID | Statement | Rand's words |
| --- | --- | --- |
| ANC-001 | The prerelease must contain an `sc-decidr` wheel, built from the sc-agent workspace, for each of the six platforms that 0.4.1 shipped. | "sc-decidr is the decidr wheel used by judge-jev and plan-anchor. why was it removed from publish list?" |
| ANC-002 | judge-jev's and plan-anchor's test suites must pass on the first prerelease with no change except the version pin. | "I would not expect public api changes unless they are discussed/cleared w/ consumers." |
| ANC-003 | Every public difference from `sc-decidr` 0.4.1 that remains must have written clearance from both consumers before the prerelease is published. | "I would not expect public api changes unless they are discussed/cleared w/ consumers." |
| ANC-004 | The phase must end with a published GitHub prerelease that judge-jev and plan-anchor have each approved. | "resulting in a /prerelease that judge-jev and plan-anchor both sign off on" |
| ANC-005 | A design must be chosen for being small; when it needs more lines than the budget allows, the architect must request the lines instead of changing the design. | "I think BAD decisions were made under the excuse of line budgets instead of keeping the design small and tight and requesting/authorizing line budget where required." |
| ANC-006 | The hexide-bd-architect principles must be applied to the design from the two consumers' call sites through the published sc-agent crates. | "I do expect hexide-bd-architect.md principles to be followed through the entire stack from judge-jev/plan-anchor through the crates published by sc-agent" |
| ANC-007 | Each consumer must store its results in its own versioned tables in the computer's session database, linked to the run that produced them. | "Yes." (2026-12-25, to the proposal to add this anchor to this phase; Rand had asked "Does the design provide extensible storage for Jev/decidr runs?") |
