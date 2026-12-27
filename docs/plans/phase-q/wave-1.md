# Phase q, wave 1: sc-agent (no public change except additions)

No existing public name, signature, default or result changes. Dev: tai.

## In the consumer template (no consumer logic)

| Function | Contract |
| --- | --- |
| `redact_sensitive(value) -> object` | (agt-waz8p.5 .51) Masks the value of every environment variable that `decidr.provider_keys()` names, and bearer tokens. Iterative. Keeps dict order, scalar types and tuples. If the names cannot be read it still masks TYPESAFE_API_KEY and bearer tokens. Never resolves a key. |
| `strict_loads(text) -> Record` | (agt-waz8p.50) `ok` with any JSON value, or `ok: False` with the error. NaN, Infinity and input nested deeper than 500 are errors. |
| `bound_depth(value, limit=100) -> object` | judge-jev's current behaviour, truncation marker included. |

`--help` and the typed DEPENDENCY.SC_DECIDR error keep working in both apps with no wheel, or one that is too old.

## In the new module `sc_agent.judging`

Plain Python, tested directly. The rendered client imports these names.

| Function | Contract |
| --- | --- |
| `decide(answers, roles, threshold, kind="directive") -> (str, float)` | (agt-waz8p.45) The current body, identical in both apps. |
| `role_answers(answers, roles) -> dict` | The current body. |
| `build_state(anchor, item) -> dict` | The current body. Output keys do not change. |
| `answer_choice(answer) -> (str, float)` | Typed answers only. The outputs of both apps are pinned in tests before the code moves. No rounding. |
| `open_results(old=None) -> Record` | The session database with the common tables registered, after copying old rows. `old` is the app's old owner name and, for each common table, its old table and column names. |
| `insert_result(...)`, `insert_run(...)`, `read_runs(...)` | One verdict with its sessions in one transaction; the end of a run; runs of one tool, always filtered by `runs.tool`. The dev proposes signatures; arch-at approves them before code. |

`check_threshold` stays in each app: seven lines that return the app's own result type.

## Common tables

SQL is data in `crates/sc-agent-schema/src/constants.rs`, under its own owner name and version. The core tables and their version do not change.

- `result_runs`: insert_seq (INTEGER PRIMARY KEY, as in `responses`), run_id (unique), repo, project, status (complete, failed, canceled), summary_json.
- `results`: run_id, seq, item_id, anchor_id, candidate_id, repeat, questions_sha256, attempts, threshold, verdict, min_confidence, leaning, error_json, detail_json, and four that one app leaves empty: questions_id, path_json, gate, question_set_version. `questions_sha256` allows NULL; judge-jev's reader still requires it.
- `result_sessions`: run_id, seq, ordinal, session_id, role. `role` has no fixed list in the table, because the apps use different roles; plan-anchor's tests pin that it writes only first, confirm and triage. `session_id` is not unique, because one session can serve several results and later runs.
- agt-phase-p.56: the hand-written getters in `sc-agent-schema/src/python.rs` use the crate's `getters!` macro.
- Keys of the other two stay (run_id, seq) and (run_id, seq, ordinal). A run that was cut off keeps its results and has no `result_runs` row.

## Copying the rows of 0.13.0 and 0.17.0

The old tables and the apps' own schema versions are not touched, so a repository still on 0.13.0 or 0.17.0 keeps working on the same computer (ai-lead's objection to the first design, which dropped the old tables).

- The copy code exists once, in `open_results`. Each app passes only its old names, so the wheel holds no app's table definition. Its tests are in sc-agent with both apps' 0.13.0 / 0.17.0 table SQL as fixtures; each app adds one test over a database its released version wrote.
- It first checks with a query whether an old row is missing, and starts the copy only then. (Opening the tables already takes a short write transaction today, in `register_schema`; the copy adds none when there is nothing to copy.)
- When an upgraded app opens the common tables, it first looks for its old owner name in `schema_versions`. If it is there, the app copies the old rows whose key is not in the common tables yet (`INSERT ... SELECT ... WHERE NOT EXISTS`), all three tables in one transaction. Not `INSERT OR IGNORE`: that would also silently skip a row that breaks a constraint. Such a row is a typed error and nothing is copied. If not, there is nothing to copy.
- It checks on every open, so runs that an older install adds later arrive too. That is safe because rows are never changed after they are written and `run_id` is a ULID: a row with the same key is the same row.
- The upgraded app writes and reads only the common tables.
- Runs are read in `insert_seq` order: the order in which they finished, as today. plan-anchor's coverage and change report let the latest run win, so start order (`run_id`) could change a verdict (runt's objection); two runs in the same millisecond would also have no fixed order. The copy inserts old runs in their old `rowid` order. Only a run that an old install finishes while an upgraded command is still running can land after that command's run.
- An old install does not see runs that an upgraded app wrote, so its coverage and history miss them while both versions are in use. The CHANGELOG of each app says so.
- Delete this copy code, and its tests, in the first release after every repository on Rand's computers has upgraded. The old tables stay until then.

Order tests, driven without timing: a run that starts first and finishes second is the latest; two runs whose ids share a millisecond keep their finish order; copied runs keep theirs.

Copy tests compare every column, `seq`, `ordinal`, run order and read-back answers, for: one app, both, neither; a cut-off run; a run still being written by the old version, then finished; a cached session shared by runs; NULL fields; a repeated copy; two handles that both saw the same row missing, the second copying after the first; a failure that rolls back; and the old version's reads and writes after the copy.

## Second track: duplicates in the shared Rust crates

From phase p's review (bead agt-o9676). A separate developer; it runs beside the first track and touches none of its files.

| Finding | Change |
| --- | --- |
| agt-phase-p.46 | one copy of the cache lookup and its key (sc-llm, sc-decision-runner) |
| agt-phase-p.47 | one place that sets the attempts on an error (sc-decision-runner) |
| agt-phase-p.49 | one list of a question's criteria names (sc-agent-types, sc-decision-runner). If the two drift, a provider is asked for one shape and checked against another. |
| agt-phase-p.53 | rusqlite's own transaction instead of a hand-written one (sc-agent-sqlite), only if lock waits and cancellation stay the same |
| agt-phase-p.55 | one merge of seed and configured model rows (sc-agent-root) |

The developer checks each against the code first and drops any that would change behaviour, an error or a public Rust item. agt-phase-p.56 (getters in `sc-agent-schema`) goes to the first track, which owns that crate.

Not here, because each changes behaviour or a public item, or is unproven: agt-phase-p.33 with .45 (how a run ends; no consumer closes a Run while it sends), .44 (moves an error from the first send to opening the Run), .50, .52, .54 and .59. They stay in agt-o9676 for the next ordinary phase.

## Budget

`sc-agent-schema` and `sc-agent-py` grow by the SQL constants and one small registration call. The dev measures both first; `sc-agent-py` is near its limit of 1020. If it does not fit, arch-at asks Rand for the lines instead of bending the design.

## Version

The wheel is 0.6.4: additions only. Both apps accept sc-decidr below 0.7, and that upper limit does not change, so an app on 0.13.0 or 0.17.0 also runs with it.

## Exit

The existing contract and 0.4.1 compatibility tests pass unchanged. Then a prerelease wheel, and one live run of both apps on it, before wave 2 merges.
