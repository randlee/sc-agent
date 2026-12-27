# Phase p, wave 2: thin client, results in the session database

Each consumer command opens one `Run`, sends through one shared client template, and stores its results in its own tables in the session database. The wave ends in the prerelease that both consumers sign off on.

- Prototype: branch `scratch/phase-p-wave-2-cut`, one commit each for p2-runner and p2-wheel.
- Order: p2-runner, p2-wheel, then p2-jj and p2-pa, each one sprint in its own repository. They do not wait for each other. p2-signoff is last.
- Budgets count added production lines at 110% to 120% of the prototype.
- `sc-lint.toml` belongs to p2-wheel: `sc-agent-py` 1020, approved by Rand on 2026-12-25 (agt-phase-p.14). The record texts of agt-phase-p.16 are approved and in ADR-SAG-0019 and REQ-SAG-0004. p2-wheel waits for two more sentences (agt-phase-p.28).

## p2-runner

Modules `sc-decision-runner`, `sc-agent-root`. Prototype 2e439fcc, +55 -8 production lines over both crates; budget 64. Crate totals: sc-decision-runner 455 of 460 (411 after wave 1), sc-agent-root 824 of 850 (821 after wave 1).

```rust
impl Run {
    // `cache` replaces the Run's setting for this call; None keeps it.
    pub fn send_with(&self, request: &Value, cache: Option<bool>) -> Result<Value, Error>;
    pub fn send_batch_with(
        &self,
        requests: &[Value],
        on_result: &(dyn Fn(usize, &Value) + Sync),
        cache: Option<bool>,
    ) -> Result<Value, Error>;
}
pub fn check_answers(questions: &Value, answers: &Value) -> Result<BTreeMap<String, Answer>, Error>;
// sc-agent-root: the project every response of the run is recorded under; reads no key
impl RunPlan { pub fn project(&self) -> Result<&str, Error>; }
```

Rand approved an offline switch on 2026-12-25 (agt-phase-p.15): `SC_AGENT_OFFLINE=1`, about 10 lines in `sc-agent-root`, with its test and budget as that bead says. It is built only after Rand approves the text of its MUST statement and jj-lead clears it for both consumers. It does not block this sprint. If both come before this sprint closes, it goes into this sprint; later, it gets its own bead.

`send` and `send_batch` keep their signatures and call the new functions with `None`, so the `decidr` command and the wheel build unchanged until p2-wheel lands.

| Path | Result |
| --- | --- |
| `cache` is `Some(false)` on a cached Run | The request is sent; the reply is stored as a new row |
| `cache` is `Some(true)` on an uncached Run | A stored reply is used when there is one |
| Fixture answers that a provider reply could not contain | `decision.schema_mismatch`, by the same function that checks replies |
| An answer without `type` | It takes its question's type; a question without `type` is a choice |

Tests: `check_answers_defaults_the_missing_types_and_keeps_the_reply_rules`, and the per-call cache cases in `src/tests.rs`.

Records: ADR-SAG-0004, ADR-SAG-0019, ADR-SAG-0020, ADR-SAG-0021, ADR-SAG-0023, REQ-SAG-0005, REQ-SAG-0007, REQ-SAG-0201, REQ-SAG-0701, REQ-SAG-0702, REQ-SAG-0901.

## p2-wheel

Modules `sc-agent-py`, `sc-agent-log`, `decidr`, plus `sc-lint.toml`. Prototype e44a781d, +64 -20 production lines over the three crates; budget 74. Crate totals: sc-agent-py 1008 of 1020 (969 after wave 1), sc-agent-log 344 of 350 (339 after wave 1), decidr 204 of 210. The template is 621 lines, from 673; it does not count toward the limit.

```rust
// sc-agent-log: `root` is new. None keeps the working directory; decidr and doctor pass None.
pub fn repository(root: Option<&Path>) -> Result<Repository, Error>;
```

Breaking for Rust callers of `sc-agent-log`; no Rust consumer is known. `CHANGELOG.md` lists it under "Breaking (Rust API)".

```python
class Run:  # new keyword repository_root=None, also on the module-level send and send_batch
    def send(self, request, *, cache: bool | None = None) -> Envelope: ...
    def send_batch(self, requests, *, on_result=None, cache: bool | None = None) -> Envelope: ...
    @property
    def identity(self) -> Envelope: ...   # {"repo", "project"}, as stored with each response

# sc_agent.decidr
def check_answers(questions, answers, *, general_log=None, tool="decidr") -> Envelope: ...

# The rendered client. Every call that can fail returns {"ok": True, "value": ...} or {"ok": False, "error": ClientError, ...}.
def open_run(mode, *, model, project=None, config_dir=None, general_log=None, timeout_secs=None,
             workers=None, cache=None, repository_root=".", consent_what="The request text"): ...
def close_run(run): ...
def check_answers(questions, answers): ...   # for a fixture; typed answers or a ClientError
def canceled(errors): ...   # by the user, not by a refused key
def call_result(run, request, *, cache=None, abort_on=frozenset(), category_codes=None): ...
def call_batch_results(run, requests, *, cache=None, abort_on=frozenset(), category_codes=None,
                       on_result=None): ...
def open_store(version, create, upgrades=()): ...
def sessions_for(session_ids, *, general_log=None): ...   # {session_id: {"answers", "request", "model_answered"}}
def result_line(job, settings, raw, error=None, *, project, result_fields=None, error_message_limit=None): ...
```

| Path | Result |
| --- | --- |
| Remote sending is not allowed | `open_run` closes the Run and returns the refusal; nothing is sent |
| The Run cannot be created, or has no project | `open_run` returns the error and leaves no Run open; nothing is sent |
| Interrupt while a call waits for replies | The Run is cancelled and one `CANCELED` failure is returned, with no partial list |
| Interrupt inside `on_result` | The Run is cancelled; the list comes back, finished requests with their result and the rest as `CANCELED` |
| An error category named in `abort_on` | The Run is cancelled; later requests fail as cancelled |
| `Run.identity` | The recorded names, also after close; no key is read. `config.missing_project` without a project. Consumers use it for their rows and derive neither name themselves; the `project` of a live result line is this one. |
| A request that is not valid JSON data | An error value from the Run; the client does not convert requests itself |
| `repository_root` given | Consent, the repo configuration, its `.env` and the recorded repository all come from that path. A path that is not a readable directory is `config.repo`. Not given: the working directory, as before (agt-phase-p.16) |
| Dry run or fixture run | No Run. `run_id` and `session_id` on the result line are null. |
| Result line | `jev-batch-result/2`. A live or fixture line has the 14 fields of ADR-SAG-0019 decision 1. A dry-run line has 15: those and `request`, the composed request, because it has no session row (agt-phase-p.16) |

New template input: `tool_version`. New package data: `sc_agent/templates/jev-batch-result.schema.json`.

Removed from the template: the answer classes, `typed_answer`, the fixture answer checks, `load_wheel`, the request size cap and `total_attempts`. The wheel or the runner already does each of these, or phase-m ANC-004 forbids it.

Consumers: judge-jev and plan-anchor. They change in p2-jj and p2-pa. Code that keeps its rendered wave 1 client still runs, because the wheel's own names only gain arguments.

Tests: `crates/sc-agent-py/tests/test_client_run.py` runs the rendered client against a local server, and CI runs it. The template and contract tests cover the rest.

Records: ADR-SAG-0004, ADR-SAG-0005, ADR-SAG-0019, ADR-SAG-0020, ADR-SAG-0021, ADR-SAG-0023, REQ-SAG-0001, REQ-SAG-0003, REQ-SAG-0004, REQ-SAG-0011, REQ-SAG-0018, REQ-SAG-0201, REQ-SAG-0701, REQ-SAG-0702, REQ-SAG-0711, REQ-SAG-0818.

## p2-jj

Repository `judge-jev`, one sprint. Prototype e42bc80 on `scratch/phase-p-wave-2` in judge-jev, two commits on develop 42f9474. The sprint sets version 0.13.0; the prototype still says 0.12.15. Added lines: production 1018 (budget 1170), tests 2165; removed: production 1920, tests 2890.

Start: when `p2-wheel` closes, not when a wheel is published. The second prerelease is published only after this sprint, in `p2-signoff`. Until then, develop and test on the wheel file that `p2-wheel` built; its path and sha256 are in that bead's report. This repository's CI cannot install that wheel, so CI passes only in `p2-signoff`.

- Tables, owned by judge-jev, version 0.1.0:

```sql
CREATE TABLE judge_jev_runs (
  run_id TEXT NOT NULL PRIMARY KEY, repo TEXT NOT NULL, project TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('complete', 'failed', 'canceled')),
  summary_json TEXT NOT NULL) STRICT;
CREATE TABLE judge_jev_results (
  run_id TEXT NOT NULL, seq INTEGER NOT NULL, item_id TEXT NOT NULL, anchor_id TEXT, candidate_id TEXT,
  repeat INTEGER NOT NULL, questions_id TEXT, questions_sha256 TEXT NOT NULL, attempts INTEGER,
  path_json TEXT, threshold REAL, verdict TEXT, min_confidence REAL, leaning TEXT,
  error_json TEXT, detail_json TEXT NOT NULL, PRIMARY KEY (run_id, seq)) STRICT;
CREATE TABLE judge_jev_result_sessions (
  run_id TEXT NOT NULL, seq INTEGER NOT NULL, ordinal INTEGER NOT NULL, session_id TEXT NOT NULL,
  role TEXT NOT NULL, PRIMARY KEY (run_id, seq, ordinal)) STRICT;
```

```python
# jev_store.py
def open_tables() -> Result[Any, ClientError]: ...
def insert_result(database, run_id, seq, row, sessions) -> Result[Any, ClientError]: ...  # one transaction per verdict
def insert_run(database, run_id, identity, status, summary) -> Result[Any, ClientError]: ...  # when the run ends
def read_run(run_id) -> Result[dict, ClientError]: ...  # {command, status, summary, results}
def quality_results(run_id) -> Result[tuple, ClientError]: ...  # (results, session ids), for jev_gate
```

| Path | Result |
| --- | --- |
| Any live command | One Run. Each verdict is stored as it is reached, the run row at the end. `drift` and `implements` store theirs when all requests have answered; an `implements` verdict is a median over its runs. After an interrupt, a rerun takes the answers of `drift` from the reply cache |
| Repo and project of a run | `Run.identity`, on the run row only. No project: `DECIDR.CONFIG`, exit 2, before anything is sent |
| Command of a run | `runs.mode`, joined on `run_id`; not stored again |
| Answers, request, answering model | `sessions_for`; no SQL on `responses` or `messages` |
| `quality --no-cache`, `implements`, `batch --repeat` above 1, a record named twice | Asked again, never from the cache |
| `jev_gate.py` with runs that share a session | `INPUT.RUN_REPEATED`, exit 2, naming `--no-cache` |
| A run read back that is unknown, of another command, failed or changed | `INPUT.RUN_MISSING`, `INPUT.RUN_COMMAND`, `INPUT.RUN_FAILED`, `INPUT.RUN_MISMATCH` |
| Interrupt | A run row with status `canceled`, no verdict printed, exit 130 |
| A run row or a close that fails after another error | The first error is the result, with the later ones in `data.causes` |
| Answers of a `batch` that arrive at the same time | Counted and printed one at a time, under a lock. No test covers the lock |
| `crosscheck_report.py` | Takes run_ids and an index, not result files. It still saves its sources in the bundle |
| Dry run or fixture run | No rows. `batch --dry-run` lines hold the composed `request`, from the template's `result_line` (REQ-JEV-0208) |
| `drift --dry-run` | Each `requests[]` entry also holds the composed `request`; on develop it lacks the model and the state (REQ-JEV-0208) |
| A list or an `__error__` object in an `implements` answers file | `DECIDR.RESPONSE_INVALID`, exit 2; the documented form never allowed them |
| `--help` without the wheel | Works, for every script and subcommand. Any other command: `DEPENDENCY.SC_DECIDR`, exit 2 |
| Output | `batch` prints each line as its answer arrives. `quality`, `drift` and `compare-definition` print `n of N done` on stderr only when stderr is a terminal |

Removed: the committed client, the batch result schema, the log and its readers, `--run-name`, `--max-request-bytes` and `JEV.CONTEXT_EXCEEDED`, and the `sc-observability` dependency.

Tests: the whole suite. The removed tests, each with the test that covers it, are in the clearance list sent to jj-lead and go into the PR. `test_decision_calls.py` finds every decision call inside the rendered client. CI also runs Linux and Windows, which the prototype did not.

Required by jj-lead for the clearance (ATM 01MAR99EHSRJEH2T7X9XPGMMRV); the prototype has none of the first two:

1. The sprint starts from judge-jev develop with PR #218 (agt-425tm) merged. That test network guard wraps `sc_agent.send` and `send_batch`; the sprint makes it also cover `Run`, and its refusal test calls `Run`.
2. Every test that opens a `Run` uses a temporary `SC_AGENT_HOME`, and a test enforces it (agt-4rc8o).
3. `jev-api.md` and `docs/cli.md` describe `/2` in the same PR.
4. The public crosscheck example rebuilds byte-identical from its committed inputs, without the session database, and a test in CI rebuilds it. The prototype does this with `run.py` and `test_crosscheck_report.py`.
5. The three answers that the reply rules refuse are corrected: `STUB_GATES` `obligations` and `checkable`, and `test_recording_paths.py` line 17. The eight that are wrong on purpose stay.

jj-lead divides the sprint inside judge-jev: logik takes the send paths, sensus the tables, readers, installer and guard, jj-quality does QA.

Records in judge-jev that change, with texts approved by Rand first: ADR-JEV-0007, ADR-JEV-0008, ADR-JEV-0011, REQ-JEV-0101, REQ-JEV-0208, REQ-JEV-0209, REQ-JEV-0222, REQ-JEV-0233.

Records: ADR-SAG-0019, ADR-SAG-0021, ADR-SAG-0023, REQ-SAG-0001, REQ-SAG-0003, REQ-SAG-0004, REQ-SAG-0008, REQ-SAG-0011, REQ-SAG-0018.

## p2-pa

Repository `plan-anchor`, one sprint. Prototype 2ce4d7c on `scratch/phase-p-wave-2` in plan-anchor, five commits on b2d3674. Added lines: production 1054 (budget 1210), tests 1251; removed: production 1715, tests 1419. Version 0.17.0.

Start: when `p2-wheel` closes, not when a wheel is published. The second prerelease is published only after this sprint, in `p2-signoff`. Until then, develop and test on the wheel file that `p2-wheel` built; its path and sha256 are in that bead's report. This repository's CI cannot install that wheel, so CI passes only in `p2-signoff`.

- Base: plan-anchor develop with PR #183 merged (sc-compose >=1.10.1). The PR and the prototype both change `install.py`, `change_report.py.j2`, `build-examples.py`, `test_install.py`, `SKILL.md.j2`, `installation-and-troubleshooting.md.j2` and `README.md`. PR #184 names the real-wheel credential test that this sprint removes; the one that lands second reconciles them.
- Tables, owned by plan-anchor, version 0.1.0:

```sql
CREATE TABLE plan_anchor_runs (
  run_id TEXT PRIMARY KEY NOT NULL, repo TEXT NOT NULL, project TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('complete', 'failed', 'canceled')),
  summary_json TEXT NOT NULL) STRICT;
CREATE TABLE plan_anchor_results (
  run_id TEXT NOT NULL, seq INTEGER NOT NULL, gate TEXT, item_id TEXT NOT NULL, anchor_id TEXT,
  candidate_id TEXT, repeat INTEGER NOT NULL, questions_sha256 TEXT, question_set_version TEXT,
  attempts INTEGER, threshold REAL, verdict TEXT, min_confidence REAL, leaning TEXT,
  error_json TEXT, detail_json TEXT NOT NULL, PRIMARY KEY (run_id, seq)) STRICT;
CREATE TABLE plan_anchor_result_sessions (
  run_id TEXT NOT NULL, seq INTEGER NOT NULL, ordinal INTEGER NOT NULL, session_id TEXT NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('first', 'confirm', 'triage')), PRIMARY KEY (run_id, seq, ordinal)) STRICT;
```

Both consumers declare similar tables, and that is intended: each tool declares its own tables and version (ADR-SAG-0023, ANC-007), and the wheel contains no table definitions. Only the store code that opens and writes tables is shared.

```python
# anchor_store.py
def open_tables() -> Result[Any, ClientError]: ...
def insert_run(store, record: RunRecord, status: str) -> Result[Any, ClientError]: ...  # one transaction
def load_runs(store, *, command, run_id=None, repos=(), projects=()) -> Result[list, ClientError]: ...
def finished_run(store, run_id, command) -> Result[dict, ClientError]: ...
```

| Path | Result |
| --- | --- |
| Any live command | One Run; its rows are written in one transaction when it ends |
| Repo and project of a row | `Run.identity`, on the run row only. No project: `config.missing_project`, before anything is sent |
| Command of a run | `runs.mode`, joined on `run_id`; not stored again |
| Answers, request, answering model | `sessions_for`; no SQL on `responses` or `messages` |
| Confirming question near the threshold | Asked again with `cache=False` |
| Interrupt | A run row with status `canceled`, no result rows, no verdict printed, exit 130 |
| Dry run or fixture run | No rows. `batch` and `bead-batch` dry-run lines hold the composed `request`, from the template's `result_line` (REQ-PA-0083) |
| `tournament --dry-run` | `data.requests` lists each composed request with its id, redacted, in place of a count (REQ-PA-0083). No request file is written |
| `__error__` in an answers file of `judge`, `check-fixtures`, `dedupe` or `rubric` | Refused as malformed, `DECIDR.RESPONSE_INVALID`, exit 2. The batch commands, `tournament` and `trace` keep it. `jev-api.md` must name the commands that accept it and say why: the entry belongs to the batch fixture format, and the other commands check answers only, with `check_answers` (condition of jj-lead, ATM 01MARAWM256WV9MK4CM8D8GCC9) |
| `--help` without the wheel | Works, for every subcommand. Any other command: `DEPENDENCY.SC_DECIDR`, exit 2 |
| `batch`, `bead-batch` | Result lines on stdout after all calls; `n of N done` on stderr only when stderr is a terminal; otherwise stderr holds only the error envelope |
| Triage answers from a fixture | Checked with `check_answers` and their real questions |
| Unknown run_id | `RUNS.NONE` |
| `coverage` with exclusions in a file without `plan`, several phases named | `VALIDATION.INPUT`; add `plan` |
| `coverage` with exclusions and runs of several repositories | `VALIDATION.INPUT`; name exactly one with `--repo` |
| `change_report` without `plan`, and the folder name finds no runs | `RUNS.NONE`, naming the guess |
| `change_report` when several repositories have runs in a phase of that name | Stops and names them; `--repo` chooses |

Removed: the committed client, the batch result schema, run files, the tournament log, the trace file and every reader of them.

Tests: the whole suite for br and for bd. The removed tests, each with the test that covers it, are in the clearance list sent to jj-lead (ATM 01MAR7283FD2D2520RT479WEC2) and go into the PR. `test_decision_calls.py` finds every decision call inside the rendered client.

Records in plan-anchor that change, with texts approved by Rand first: ADR-PA-0001, ADR-PA-0017, REQ-PA-0010, REQ-PA-0013, REQ-PA-0083, REQ-PA-0088.

Records: ADR-SAG-0019, ADR-SAG-0021, ADR-SAG-0023, REQ-SAG-0001, REQ-SAG-0004, REQ-SAG-0011, REQ-SAG-0018.

## p2-signoff

Module `release`. No code; budget 0. `p2-wheel`, `p2-jj` and `p2-pa` must be merged on their branches.

1. After the wave's reviews are triaged, publish the second prerelease from the top wave branch with `/prerelease --publish`, as in wave 1. The stack lands on the integration branch after the sign-off. Its number is the next free one. Rand's written request is needed (ADR-SAG-0017).
2. Each consumer sets that version as the lower bound of its installer's range and as its test pin. The prototypes say 0.5.2, which would also accept the first prerelease, whose template is older. Its own CI then installs the prerelease and passes on Linux, macOS and Windows. No consumer PR merges to its develop before this.
3. Rand attends one live run in each consumer. No agent makes a provider call or reads the keychain.
4. jj-lead approves in writing, separately for judge-jev and for plan-anchor. Then the consumer PRs merge.

A later fix that changes the wheel means a new prerelease and new approvals.

Records: ADR-SAG-0017.
