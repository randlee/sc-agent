# Phase q, wave 1: sc-agent (additions only)

No existing public name, signature, default or result changes. Dev: tai.

## In the consumer template (no consumer logic)

| Function | Contract |
| --- | --- |
| `redact_sensitive(value) -> object` | Masks the value of every environment variable that `decidr.provider_keys()` names, and bearer tokens. Iterative. Keeps dict order, scalar types and tuples. If the names cannot be read it still masks TYPESAFE_API_KEY and bearer tokens. Never resolves a key. |
| `strict_loads(text) -> Record` | `ok` with any JSON value, or `ok: False` with the error. NaN, Infinity and input nested deeper than 500 are errors. |
| `bound_depth(value, limit=100) -> object` | judge-jev's current behaviour, truncation marker included. |

## In the new module `sc_agent.judging`

Plain Python, tested directly. The rendered client imports these names.

| Function | Contract |
| --- | --- |
| `decide(answers, roles, threshold, kind="directive") -> (str, float)` | The current body, identical in both apps. |
| `role_answers(answers, roles) -> dict` | The current body. |
| `build_state(anchor, item) -> dict` | The current body. Output keys do not change. |
| `answer_choice(answer) -> (str, float)` | Typed answers only. The outputs of both apps are pinned in tests before the code moves. No rounding. |
| `open_results() -> Record` | The session database with the common tables registered. |
| `insert_result(...)`, `insert_run(...)`, `read_runs(...)` | One verdict with its sessions in one transaction; the end of a run; runs of one tool, always filtered by `runs.tool`. The dev proposes signatures; arch-at approves them before code. |

`check_threshold` stays in each app: seven lines that return the app's own result type.

## Common tables

SQL is data in `crates/sc-agent-schema/src/constants.rs`, under its own owner name and version. The core tables and their version do not change.

- `result_runs`: run_id, repo, project, status (complete, failed, canceled), summary_json.
- `results`: run_id, seq, item_id, anchor_id, candidate_id, repeat, questions_sha256, attempts, threshold, verdict, min_confidence, leaning, error_json, detail_json, and four that one app leaves empty: questions_id, path_json, gate, question_set_version. `questions_sha256` allows NULL; judge-jev's reader still requires it.
- `result_sessions`: run_id, seq, ordinal, session_id, role. `role` has no fixed list. `session_id` is not unique, because one session can serve several results and later runs.
- Keys stay (run_id, seq) and (run_id, seq, ordinal). A run that was cut off keeps its results and has no `result_runs` row.

## Moving the rows of 0.13.0 and 0.17.0

No new mechanism. Each app raises its own schema version, and that upgrade step copies its three tables into the common ones and drops the old ones. `register_schema` already runs a step in one transaction, once, and rejects any other version. The common tables are registered first.

Consequence: all repositories on a computer share the database. After one repository runs the new judge-jev or plan-anchor, a repository still on 0.13.0 or 0.17.0 gets a version error from its live commands until it is upgraded. ADR-SAG-0023 already prescribes that before schema 1.0.

Copy tests compare every column, `seq`, `ordinal`, run order and read-back answers, for: one app, both, neither; a cut-off run; a cached session shared by runs; NULL fields; a step that fails and rolls back.

## Budget

`sc-agent-schema` and `sc-agent-py` grow by the SQL constants and one small registration call. The dev measures both first; `sc-agent-py` is near its limit of 1020. If it does not fit, arch-at asks Rand for the lines instead of bending the design.

## Exit

The existing contract and 0.4.1 compatibility tests pass unchanged. Then a prerelease wheel, and one live run of both apps on it, before wave 2 merges.
