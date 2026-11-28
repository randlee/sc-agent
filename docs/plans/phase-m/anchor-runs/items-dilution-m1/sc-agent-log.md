# agt-m-1-sc-agent-log: sc-agent-log layer-1 work

Extract existing common logger setup into sc-agent-log, layer 1, preserving the baseline default and caller-injected logger behavior. Only crates/sc-agent-log/ is owned; callers consume its contract.

## Design

log::setup(args, injected_logger, cancel) resolves repository/home/environment/log root once and returns options/location plus owned-or-borrowed logger context to either caller. The doctor library operation uses these resolved inputs; surfaces only parse/marshal. Logger injection keeps the exact caller instance and all its configuration, including level and sinks; preserve caller-owned flush/close handling and create no second Logger. Derivative tools use sc-agent default logging in production; only their tests may use the logger-injection path. report/after_failure keep the original error id/message and append log-write failure as at 69ebb1dd; the existing shared JSON adapter is preserved.

Default production loggers resolve <SERVICE>_LOG_ROOT (default ~/.sc-agent) once and write the fixed logs/<service>.log.jsonl path under that root. Injected loggers are exempt from this default path.

General log writes use sc-observability and its rotation/deletion policy; sc-agent adds no retention policy.

### Governing records (Raptor-served)

### REQ-SAG-0003: Log locations and retention

Definitions: sc-agent is the crates and CLIs of this repository. A CLI is one of the command-line programs decidr or sitr; `<cli>` is its name in lower case and `<CLI>` in upper case. A Logger is an sc-observability logger that a caller passes to a CLI's library entry point. The general log is the diagnostic log of one entry point (ADR-SAG-0021); decidr's is `decidr.log.jsonl` and sitr's is `sitr.log.jsonl`. The generated client is the Python module a consumer renders from the sc-decidr wheel's sc-compose template (REQ-SAG-0018). The client name is the consumer's product name, a constant in the generated client, and equals its `agent_role` (REQ-SAG-0004), such as `plan-anchor` or `judge-jev`. The client Logger is the Logger the generated client obtains from the wheel under the client name (REQ-SAG-0008). `<CLIENT>_LOG_ROOT` is the environment variable named by the client name uppercased with hyphens replaced by underscores. The client's logs are the general log the client Logger writes.

With no Logger injected, each CLI MUST write its general log to `~/.sc-agent/logs/<cli>.log.jsonl`.

When `<CLI>_LOG_ROOT` is set and non-empty, that CLI MUST use its value in place of `~/.sc-agent`.

When `<CLIENT>_LOG_ROOT` is set and not empty, the generated client MUST use that folder in place of `~/.sc-agent/` for its logs.

A CLI run of decidr with nothing configured writes `~/.sc-agent/logs/decidr.log.jsonl`.

A CLI run of sitr with nothing configured writes `~/.sc-agent/logs/sitr.log.jsonl`.

A CLI run of decidr with `DECIDR_LOG_ROOT` set to `<dir>` writes `<dir>/logs/decidr.log.jsonl`.

A unit test sets `<CLIENT>_LOG_ROOT` to a test folder, makes one sc-decidr call, and finds the general log under that folder and nothing under `~/.sc-agent/`.

Inspection of `rg -n 'rotat|prune|retention' crates/` shows no code that removes a general log.

### REQ-SAG-0005: Session log rows and run links

Definitions: A query is one decision request sent through `send`, or one request of a `send_batch` call. A query's session log is the session rows in the repository's SQLite database. A session row is the record of one query whose model call succeeded and its result. A failed call is one that ends in an error (auth, busy, quota, network or cancel).

For every query whose model call succeeded, sc-agent MUST append a session row to the query's session log.

sc-agent MUST NOT append a session row for a failed call; the error goes to the general log.

Three sends with `repo` `github.com/randlee/sc-agent`, `agent_role` `rust-developer` and `project` `phase-b` add three rows.

One Python `sc_agent.send` adds one row.

A `decidr` CLI send with `repo` `github.com/randlee/sc-agent`, `agent_role` `rust-developer` and `project` `phase-b` adds one row.

A query sent four times after three busy responses adds one row.

A send that fails with a 401 adds no row.

### REQ-SAG-0503: doctor warns about models missing from the catalog

Definitions: The catalog is the provider tables built into sc-agent. A provider's model list is what the provider's models endpoint returns.

`decidr doctor` MUST compare each configured provider's model list with the catalog.

`decidr doctor` MUST warn about every model a provider lists that is in no provider table, naming the provider and the model.

`decidr doctor` MUST list every detected provider key in the order sc-agent would use it.

For each detected key, `decidr doctor` MUST show the source it came from: the environment, the repository-root `.env`, or the platform keyring.

With a provider listing a model that is in no provider table, `decidr doctor` prints a warning naming that provider and model.

When every listed model is in the catalog, `decidr doctor` prints no missing-model warning.

With Anthropic and OpenRouter keys both set, `decidr doctor` lists both in the order sc-agent would use them.

## Acceptance

Controlled logger tests verify default log-root/path resolution, preservation of the caller instance and its configuration, caller-owned lifecycle, and shared setup. No second Logger or fabricated session-write success. Tests drive controlled inputs, without timing, sleeps, races or load.

## Notes

Dilution-test candidate for the sc-agent-log work currently carried by m-1; not a new bead or a claim of implementation completion. The same layer-1 contract has no ownership of other crates.
