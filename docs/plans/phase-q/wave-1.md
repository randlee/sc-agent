# Phase q, wave 1: shared code in sc-agent, clean-up in both apps

No existing public name, signature, default or result of `sc-decidr` 0.6.3 changes. Bases: sc-agent 790c3a5d; judge-jev develop 88a96d32 and plan-anchor develop 3841775c, whose files are those of the released 0.13.0 and 0.17.1. The app clean-up does not need the new wheel, so it runs beside the sc-agent work. Every repository uses the branch `wave/phase-q-1`; the apps cut theirs from their own `develop`.

| Bead | Repository | Files it owns | Waits for |
| --- | --- | --- | --- |
| q1-judging | sc-agent | crates/sc-agent-schema/, crates/sc-agent-py/ except the template, version files, CHANGELOG.md | - |
| q1-template | sc-agent | consumer.py.j2, its tests and type check | q1-judging, whose module it calls |
| q1-runner | sc-agent | crates/sc-decision-runner/, crates/sc-agent-types/ | - |
| q1-jj-install, q1-jj-scripts | judge-jev | install.py, settings script, scripts/gen_install_data.py, scripts/check_version_sync.py, CI; every other script and CHANGELOG.md | - |
| q1-pa-install, q1-pa-scripts | plan-anchor | install.py, settings script, site build, test guard; every other skill script and CHANGELOG.md | - |
| q1-prerelease | all | none | the three sc-agent beads |

Where two beads share a repository, the one without CHANGELOG.md sends its lines to the other in its report.

## q1-judging

Records: ADR-SAG-0004, ADR-SAG-0019, ADR-SAG-0023, REQ-SAG-0016, REQ-SAG-0018

**Constants** in `crates/sc-agent-schema/src/constants.rs`. The core tables and their version do not change.

```rust
pub const RESULTS_OWNER: &str = "sc-agent-results";
pub const RESULTS_SCHEMA_VERSION: &str = "0.1.0";
pub const RESULT_COLUMNS: [&str; 18] = ["item_id", "anchor_id", "candidate_id", "repeat", "questions_id",
    "questions_sha256", "question_set_version", "gate", "attempts", "path_json", "threshold", "verdict",
    "min_confidence", "leaning", "error_json", "detail_json", "run_id", "seq"];
pub const RESULTS_CREATE_SQL: [&str; 3] = [RESULT_RUNS_TABLE_SQL, RESULTS_TABLE_SQL, RESULT_SESSIONS_TABLE_SQL];
pub const INSERT_RESULT_RUN_SQL: &str; // run_id, repo, project, status, summary_json
pub const INSERT_RESULT_SQL: &str;     // RESULT_COLUMNS, in that order
pub const INSERT_RESULT_SESSION_SQL: &str; // run_id, seq, ordinal, session_id, role
```

All three tables are STRICT, like the apps' tables today.

- `result_runs`: insert_seq INTEGER PRIMARY KEY; run_id TEXT NOT NULL UNIQUE; repo, project TEXT NOT NULL; status TEXT NOT NULL CHECK (complete, failed, canceled); summary_json TEXT NOT NULL.
- `results`: run_id TEXT NOT NULL; seq INTEGER NOT NULL; item_id TEXT NOT NULL; repeat INTEGER NOT NULL; detail_json TEXT NOT NULL; attempts INTEGER; threshold and min_confidence REAL; every other column TEXT; all but the first five allow NULL. Primary key (run_id, seq).
- `result_sessions`: run_id, session_id, role TEXT NOT NULL; seq, ordinal INTEGER NOT NULL. Primary key (run_id, seq, ordinal). `role` has no list and `session_id` is not unique: the apps use different roles, and one session can serve several results.
- No foreign key: the apps' tables have none today, and a new one could refuse a row that is accepted now.

`crates/sc-agent-schema/tests/columns.rs` checks that INSERT_RESULT_SQL names RESULT_COLUMNS and that RESULTS_CREATE_SQL is complete, as it does for responses.

**Bindings.** `register` in `crates/sc-agent-py/src/decidr.rs` adds the seven constants to `sc_agent._native` with `module.add`, as it adds TYPESAFE, and `_native.pyi` names them. They are not public: `sc_agent.decidr` does not export them. agt-phase-p.56: the two getters of MessageRow in `sc-agent-schema/src/python.rs` use the crate's `getters!` macro.

**Module** `crates/sc-agent-py/python/sc_agent/judging.py`, plain Python with inline types. Every function that touches the database returns the wheel's envelope (`{"ok": True, "value": ...}` or `{"ok": False, "error": ...}`) and raises nothing.

```python
Envelope = dict[str, Any]

def answer_choice(answer: Any) -> tuple[str, float]: ...
def role_answers(answers: Mapping[str, Any], roles: Mapping[str, str | None] | None) -> dict[str, tuple[str, float]]: ...
def decide(answers: Mapping[str, Any], roles: Mapping[str, str | None], threshold: float,
           kind: str = "directive") -> tuple[str, float]: ...
def build_state(anchor: Mapping[str, Any], item: Mapping[str, Any]) -> dict[str, Any]: ...

def open_results(*, tool: str, general_log: Any = None, old_prefix: str | None = None) -> Envelope: ...
def insert_result(database: decidr.Database, run_id: str, seq: int, row: Mapping[str, Any]) -> Envelope: ...
def insert_run(database: decidr.Database, run_id: str, identity: Mapping[str, str], status: str,
               summary: Mapping[str, Any], results: Sequence[Mapping[str, Any]] = ()) -> Envelope: ...
def read_runs(database: decidr.Database, tool: str, *, run_id: str | None = None, mode: str | None = None,
              repos: Sequence[str] = (), projects: Sequence[str] = ()) -> Envelope: ...
```

- `decide`, `role_answers`, `build_state`: the bodies both apps have today (judge-jev jev_judge.py.j2:738-810, plan-anchor jev_judge.py.j2:1628-1642 and 1730-1787; they are identical).
- `answer_choice`: a `NoulAnswer` (the yes/no answer type of `sc_agent.decidr`, whose `noul` field is the probability p of yes) gives `("yes" if p >= 0.5 else "no", abs(p - 0.5) * 2)`; every other answer type gives `(choice, confidence)`. No rounding. plan-anchor's `float()` is not needed, because the wheel's typed answers already hold floats; a test pins that.
- `row` is one result: the plain columns of RESULT_COLUMNS by name, plus `path`, `error` and `detail` as JSON values and `sessions` as `[(session_id, role)]` in the order asked. A missing `detail` is stored as `{}`, any other missing column as NULL. The caller passes values that are already JSON and already redacted, so stored content stays what each app stores today.
- `insert_result` writes one result and its sessions in one transaction (judge-jev writes each verdict as it arrives). `insert_run` writes the end of a run; `results`, numbered from 0, go into the same transaction (plan-anchor writes a whole run at once).
- `read_runs` returns the runs whose `runs.tool` is `tool`: finished runs in `insert_seq` order, then unfinished ones in the order they started. Each is `{run_id, mode, repo, project, status, summary, results}`; `status`, `repo`, `project` and `summary` are None for an unfinished run. A result has every plain column, `path`, `error` and `detail` decoded, and `sessions` as `[{session_id, role}]`. It uses three queries however many runs there are, and reads the runs first, so a run it reports as finished has all its results. A stored value that is not valid JSON returns an error with the existing id `log.sqlite_value` that names the run.
- Finish order decides, not `run_id`: plan-anchor's coverage and change report let the latest run win.

**Copying old rows.** `old_prefix` is the prefix of the tables that the app's releases before this one wrote (`judge_jev_`, `plan_anchor_`); the app's `tool` name is their owner in `schema_versions`. The wheel holds no app's name or table definition.

1. Open the database, register the common tables. Without `old_prefix`, or when `schema_versions` has no row for `tool`, stop here.
2. Ask with one query whether an old row is missing from the common tables, in any of the three. If not, stop: nothing is written.
3. Copy all three tables in one `execute_batch`: `INSERT INTO ... SELECT ... WHERE NOT EXISTS (same key) ORDER BY rowid`. The result columns are those the old table has (`pragma_table_info`). Never `INSERT OR IGNORE`: a row that breaks a constraint is an error and nothing is copied.

It runs on every open, because an install still on 0.13.0 or 0.17.x keeps adding runs. That is safe: rows never change after they are written and `run_id` is a ULID, so the same key is the same row. The old tables and their version are never touched. An old install does not see runs written by an upgraded one; Rand approved that, and each app's CHANGELOG says it. The copy and its tests are deleted in the first release after every repository on Rand's computers has upgraded.

**Tests**, in `tests/contract/test_judging.py` (CI runs that folder), each with its own temporary SC_AGENT_HOME, none depending on time:

- verdict rules: a table of cases per kind and verdict, with values taken from both apps' current functions before the code moves;
- order: a run that starts first and finishes second is the latest; two run ids of the same millisecond keep their finish order; copied runs keep theirs;
- copy, with both apps' released table SQL as fixtures: one app, both, neither; a cut-off run; a run still being written by the old version and finished later; a session shared by runs; NULL fields; a second open writes nothing; two handles that both saw the same row missing; a refused row rolls everything back; the old version's tables unchanged afterwards. Every column, seq, ordinal and the run order are compared;
- `read_runs`: other tools' runs are not returned; an unfinished run; a damaged `detail_json`.

**Version.** The workspace becomes 0.6.4 (additions only; both apps accept `>=0.6.3,<0.7`). CHANGELOG.md names the module, the tables and the three template helpers.

Budget: about 215 lines of Python, 60 of SQL constants, 9 of Rust, minus 6: 278 estimated, 320 allowed. sc-agent-py stays under its limit of 1020 (988 now); constants files are not counted.

## q1-template

Records: ADR-SAG-0019, ADR-SAG-0023, REQ-SAG-0018

Additions to `consumer.py.j2`. Nothing in it changes or goes; `open_store` stays.

```python
def redact_sensitive(value: Any) -> Any: ...
def strict_loads(text: str) -> Record: ...
def bound_depth(value: Any, limit: int = 100) -> Any: ...
def open_results(old_prefix: str | None = None) -> Record: ...
```

- `redact_sensitive`: judge-jev's iterative version (jev_errors.py.j2:18-65). It masks the value of every environment variable that `decidr.provider_keys()` names, and bearer tokens. The names are read once per process; if they cannot be read, only TYPESAFE_API_KEY is used. Values are read from `os.environ` at each call. An empty value masks nothing. It never resolves a key and never fails. Dict order, scalar types and tuples are kept.
- `strict_loads`: judge-jev's checks (jev_judge.py.j2:183-217): NaN, Infinity, a lone surrogate and nesting deeper than 500 are refused. `ok` holds the value; otherwise the error is a ClientError `INPUT.MALFORMED` whose message is the parser's own text, so each app can keep its wording.
- `bound_depth`: judge-jev's version (jev_judge.py.j2:158-184), marker text included.
- `open_results`: calls `sc_agent.judging.open_results` with this client's Logger and CLIENT_NAME, and turns a failure into the client's record with `decode_result`, as `open_store` does.

The three helpers take any text or value and know nothing of answers, verdicts or trees, so REQ-SAG-0018 allows them here. The rendered client works with both values of `sitr`.

Tests in `tests/contract/test_template.py`: redaction of two configured keys, a failing `provider_keys`, tuples, order, and a value nested 1000 deep; strict_loads for each refusal and for depth 500 and 501; bound_depth at 100 and 101; open_results on an empty database.

Budget: 120 estimated, 138 allowed.

## q1-runner

Records: ADR-SAG-0004, REQ-SAG-0016

Two duplicates from phase p's review, both inside the runner, with no change in behaviour.

- agt-phase-p.49: `check_answer_shape` in `validation.rs` derives the expected names itself, and `answer_schema` derives them again for the provider. If they drift, a provider is asked for one shape and checked against another. Take the names from `answer_schema(question)["properties"]["probabilities"]["required"]`. Checked at the base: a choice without an object of criteria and a score without an array of criteria give an empty list in both, so every accepted answer, refusal and message stays the same. No change in sc-agent-types for this.
- agt-phase-p.47: `answer` in `lib.rs` sets `attempts` on an error by hand. sc-agent-types already has `attempted(failure, sends)`; make it `pub` and use it. `tag` stays: it sets attempts only under a condition.

Not done, after reading the code at the base:

- agt-phase-p.46 (cache key written twice): one shared copy costs about 14 lines in sc-agent-types, which has one line left, to remove about 16. `CacheKey` is a struct, so the compiler already refuses a copy that misses a field.
- agt-phase-p.53 (rusqlite's own transaction): a failed rollback is now recorded as a cause on the error; rusqlite's would drop it. That changes an error.
- agt-phase-p.55 (model rows merged twice): the two places need different orders, and sharing one line saves nothing.

Tests: the existing ones, plus one table that checks for each question type that the names asked for are the names accepted.

Budget: 13 lines removed estimated, -11 allowed.

## q1-jj-install

Records: ADR-SAG-0019

judge-jev's installer side. Findings agt-waz8p.43 .44 .48 .49 .54 .57.

- .43: delete `scripts/gen_install_data.py`, `install/legacy-owned.json`, the loader and fields in `install.py` that read them, the CI step and the tests that plant old hashes. Recovery of an install without a lock file, locked upgrades, backups and retirement stay, with their tests.
- .44: `install.py` loads the packaged `judge_jev_settings.py.j2` with its existing `_load_plain_script`, instead of repeating parse, render, write and checks. It never reads an installed copy, which may have been edited, and never copies a parent folder's consent into the destination. Files written before and after are byte-identical.
- .48: `reports_dir` with a `..` part is refused with the settings script's existing error for a bad path (approved).
- .49: git in the consent path gets a time limit, as plan-anchor's has; the limit gives the existing "not a repository" result. Test it with an injected runner that reports a timeout, not with a clock.
- .54: a pre-release wheel below the minimum is refused (approved). The version range is written once; a test checks that the script's static metadata agrees and that `install_sc_decidr_ci.py` still reads it.
- .57: CI fails a pull request that changes shipped files without raising VERSION, with plan-anchor's rule.

Budget: 545 lines removed and 45 added estimated (-500), -425 allowed.

## q1-jj-scripts

Records: REQ-SAG-0018

judge-jev's skill scripts. Findings agt-waz8p.27 .29 .30 .32 .34 .37 .38 .39 .46.

First save the output, exit code and stored rows of every changed command on its offline fixtures, for the comparison in q2-signoff (`/Users/randlee/.config/atm/share/judge-jev/phase-q/before/`, not committed).

- .27: move `record_iri` (used at jev_judge.py.j2:121 and 1288) out of `jev_runs`, then delete `jev_ports`, `jev_runs`, `compile_wave` and `tree_digest` with their tests. Starts when the approved texts of ADR-JEV-0006, 0007, 0008 and docs/cli.md are on judge-jev's develop. The other findings do not wait for it.
- .29 .32 .37 .38 .39: one copy each of record selection, answer dispatch, record text and relation names, tree rule matching, the raising argument parser, and the default model and threshold.
- .30: only code that cannot be reached goes, with references to things that do not exist. `--anchors` stays accepted.
- .34: a check goes only where the wheel's guarantee is shown in the pull request and no injected provider reaches it.
- .46: pin every case of the cancel checks first (one also knows a `decision.cancelled:` prefix); merge only if every case gives the same result.
- `test_jev_batch.py:480` waits on a clock (`released.wait(60)`). Redesign it so the test delivers completions by hand; its assertions stay.

Budget: 580 lines removed estimated, -490 allowed.

## q1-pa-install

Records: ADR-SAG-0019

plan-anchor's installer side. Findings agt-waz8p.44 .53 .55 .56.

- .44: as in judge-jev. The settings template names its tracker in the text (`TRACKERS = ("{{ tracker }}",)`); make the tracker a value the rendered script fills in, so the installer can load the same file. Installed files stay byte-identical for br and for bd, apart from that line.
- .55: every sc-compose stage is checked for ScError, not only `compose_file`.
- .53: the offline test guard refuses a run whose SC_AGENT_HOME is not temporary. Preventive; no leak was seen.
- .56: the site build does not use `%-d`, which fails on Windows.

Budget: 180 lines removed and 10 added estimated (-170), -145 allowed.

## q1-pa-scripts

Records: REQ-SAG-0018

plan-anchor's skill scripts. Findings agt-waz8p.1 .2 .6 .9 .10 .11 .12 .13 .15 .17 .18 .19.

First save the output, exit code and stored rows of every changed command on its offline fixtures (`/Users/randlee/.config/atm/share/sc-ai/phase-q/plan-anchor-before/`, not committed).

- .1: delete `verify_resolved_agent` with its test; no script calls it and no document names it. The attestation functions, their schema and the runner contract stay: a document tells agents to write attestations, so removing them is a visible change that Rand has not approved (agt-phase-q.4).
- .2: `shape` loses `--max-code-lines` and the "size after code reduction" figure (approved), with `reduce_code` and what only it uses.
- .6: the change report reads the git log and each version of `issues.jsonl` once per run; bead-batch asks the tracker once for many items. `br` children return full items; do not assume `bd children` does: compare real output field by field and keep the single read where a field is missing. One missing id must not fail the others.
- .9: the copies differ on an empty entry (one falls back to `*`) and on lists. Pin both first, share the common part, keep each caller's rule. If that saves no lines, leave it.
- .10 keeps the RUBRIC.QUESTIONS message. .11 keeps the literal field_a, field_b and field. .12 keeps the subparser class and the CLI envelopes. .13: change_report keeps its own lookup; the other two become one. .19: one definition of the allowed values; every check and message in `drift_problems` stays.
- .15: a unique temporary name stops two writers sharing one half-written file. It does not stop one overwriting the other's change, and the pull request must not claim that.
- .17 .18: one model map; one function for the statements of a record. No new stored field.

Budget: 173 lines removed and 8 added estimated (-165), -140 allowed.

## q1-prerelease

Records: ADR-SAG-0017

1. Publish the GitHub prerelease 0.6.4 from the wave branch when its checks pass on Linux, macOS and Windows. Never to PyPI or crates.io.
2. Both apps' whole test suites pass at their bases with only the wheel changed.
3. ai-lead runs the live sign-off script once for both apps at their bases on this wheel. Wave 2 does not merge before that passes. Its development does not wait: it uses the wheel q1-judging builds.
