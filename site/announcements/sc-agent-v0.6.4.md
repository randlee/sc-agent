# sc-agent v0.6.4 — shared judging rules, one result store, and the client helpers both apps duplicated

**Released:** December 28, 2026 · **Tag:** `v0.6.4` · **Previous stable:** `v0.6.3` (December 27, 2026) · **Last announced:** `v0.6.0` (December 26, 2026)

**Install:**
`pip install sc-decidr` (Python 3.11+, one wheel with `sc_agent.decidr`, `sc_agent.sitr` and `sc_agent.judging`) ·
`brew install randlee/tap/decidr` ·
`scoop install randlee/decidr` ·
`winget install --id randlee.decidr --exact` ·
platform archives, no Rust toolchain needed, on [GitHub Releases](https://github.com/randlee/sc-agent/releases/tag/v0.6.4)

[README](https://github.com/randlee/sc-agent/blob/main/README.md) · [CHANGELOG](https://github.com/randlee/sc-agent/blob/main/CHANGELOG.md) · [Release v0.6.4](https://github.com/randlee/sc-agent/releases/tag/v0.6.4) · [Docs](https://randlee.github.io/sc-agent/)

**If you are on 0.6.0, 0.6.1 or 0.6.2, upgrade.** Those builds wait on an unanswered OS
keychain prompt with no limit, so a locked or approval-pending keychain hangs a decision call
instead of failing it. `v0.6.3` put the 15-second bound back; `v0.6.4` carries that fix
forward. Everything below is additive on top of `v0.6.0`'s compatibility surface.

Two stable cuts have shipped since the v0.6.0 announcement and neither had one of its own:
`v0.6.3` (the keychain fix) and `v0.6.4` (the phase-Q cut that moves judge-jev and
plan-anchor onto shared code). This announcement covers both, plus the CHANGELOG's `0.6.2`
entry, which shipped inside them.

## What ships

- **`sc_agent.judging`** — the verdict rules that judge-jev and plan-anchor each carried a copy
  of: `decide`, `role_answers`, `answer_choice`, `build_state`, and the `directive` /
  `prohibition` rule sets, brought out of the consumer template and into the wheel.
- **A shared result store** — `result_runs`, `results` and `result_sessions`, 18 result columns,
  registered under the schema owner `sc-agent-results` 0.1.0 through the same `database` /
  `reader` surface as the core tables (ADR-SAG-0023).
- **Migration from consumer-prefixed tables** — `open_results(tool=…, old_prefix=…)` copies
  `<prefix>runs`, `<prefix>results` and `<prefix>result_sessions` into the shared tables, only
  the rows that are missing, ordered by `rowid`.
- **Consumer-template helpers** — `redact_sensitive`, `bound_depth` and `strict_loads` in
  `consumer.py.j2`, so a generated client masks keys and bounds depth without a hand-copied
  copy of either.
- **`tool_version` is a required template input** — recorded on every Run and result line.
- **The keychain wait is bounded again** (v0.6.3) — 15 seconds, then `secrets.keyring_timeout`.
- **`sc_agent_log::repository` takes `Option<&Path>`** — `None` means the working directory.

---

## Verification-tool author (judge-jev, plan-anchor, other judging consumers)

**As a verification-tool author, I want the verdict rules and the result tables to live in the wheel, so that two apps checking the same anchors cannot drift apart on what "satisfied" means or how a run is recorded.**

The rules are now one implementation, in `sc_agent.judging`, outside the consumer template.
`decide(answers, roles, threshold, kind=…)` returns a verdict and a confidence from the
per-role answers, with `kind="directive"` and `kind="prohibition"` as the two rule sets —
a prohibition asks the compliance question in the negative, so an item that simply refrains
is not scored as missing. The verdict vocabulary is fixed: `satisfied`, `not_addressed`,
`contradicted`, `not_applicable`, `underspecified`, `asserted_only`. `role_answers` collapses
either answer shape (`choice`/`confidence`, or a `noul` probability) to the same pair,
`answer_choice` does it for a single answer, and `build_state` builds the anchor/item state
block both tools had written separately.

Storage is shared too. `open_results(tool=…, old_prefix=…)` registers the
`sc-agent-results` schema on the per-computer database and hands back the same handle
`decidr.database()` does; `insert_run` writes a run row plus its result rows and their
sessions in one batch; `insert_result` appends one result; `read_runs(database, tool,
run_id=…, mode=…, repos=…, projects=…)` reads them back joined to the session `runs`
table, with `path`, `error` and `detail` decoded from JSON and `sessions` reassembled per
result. `result_runs` carries the identity (`repo`, `project`), a status of `complete`,
`failed` or `canceled`, and a summary; `results` is keyed on `(run_id, seq)` across the 18
documented columns; `result_sessions` records which sessions a result used and in what role.
All three are `STRICT` tables, so a wrong type fails at the write rather than at the report.

The migration is the part to run once. Pass `old_prefix` — for judge-jev, the prefix its
tables were created under — and `open_results` copies the old rows into the shared tables
where a row with the same key is not already present, per table, in `rowid` order. It reads
the column list from `pragma_table_info` rather than assuming one, so it copies what the old
table has. Re-running it copies nothing: the `NOT EXISTS` guard makes it idempotent. The old
tables are left in place, so a rollback to a pre-0.6.4 consumer still finds its data.

## Consumer-template maintainer (plan-anchor, judge-jev generators)

**As a consumer-template maintainer, I want the generated client to carry the redaction, depth and strict-JSON helpers, so that regenerating a consumer stops re-adding a hand-maintained copy of each one.**

`consumer.py.j2` now emits three helpers that every consumer had been carrying by hand.
`redact_sensitive` masks each provider key present in the environment and any `Bearer <token>`
it finds, walking with an explicit stack instead of recursion, so a deeply nested payload
cannot turn a log call into a traceback. `bound_depth` replaces containers past
`EMIT_MAX_DEPTH` (100) with a truncation marker — again iteratively — so an emitted document
is always printable. `strict_loads` returns `INPUT.MALFORMED` for JSON containing `NaN` or
`Infinity`, for containers nested past `JSON_MAX_DEPTH` (500), and for anything that will not
encode as UTF-8, where `json.loads` alone accepts the first two.

Two contract changes come with them. `tool_version` is a required template variable, recorded
as `TOOL_VERSION` and stamped on every Run and result line, so a stored result names the tool
build that produced it. And the generated client's command shape is now one Run per command —
`open_run` at the start, every call on that run, `close_run` at the end — replacing the
per-call imports the earlier template used. Regenerate and re-run the consumer preflight;
`tests/contract/test_template.py` covers the helper behaviour and the variable contract.

## Operator running `decidr` and `sitr`

**As an operator, I want a keychain prompt I have not answered to fail the call instead of hanging it, so that an unattended decision job does not sit forever on a locked keychain.**

v0.6.3 restored the 15-second limit on an unanswered OS keychain read. When it expires the
call returns `secrets.keyring_timeout` with guidance to approve access or set the key in the
environment or a repo-root `.env`, rather than blocking on a prompt nobody is there to answer.
0.6.0 through 0.6.2 waited without a limit — on macOS a locked login keychain or a pending
approval dialog was enough to stall a decision call indefinitely. The command surface is
otherwise unchanged from v0.6.0: `decidr send`, `decidr doctor`, `sitr query`, `sitr languages`
and `sitr queries` behave as announced there, the macOS archives still install without Python,
and the package channels ship the same binaries at 0.6.4.

## Rust embedder using `sc-agent-log`

**As a Rust embedder, I want `sc_agent_log::repository` to take an optional path, so that I can log to the repository the process is standing in without threading a path through from `main`.** — niche

`sc_agent_log::repository` now accepts `Option<&Path>`: pass `None` and it uses the working
directory. This is the one breaking Rust API change in this range (the CHANGELOG records it
as `0.6.2`); callers that already pass a `&Path` need `.into()` or `Some(…)`. Nothing else in
the Rust surface moved — `RunArgs`, `Runner`, `ModelEntry`, `KeyringError`, `key`, `workers`,
`PROVIDERS`, `Provider`, `Wire` and `TYPESAFE` are still in `sc_agent_config` without
re-exports, `SESSION_DB_FILE` and the provider-carrying `CacheKey` are as v0.6.0 described
them, and the Phase Q work is Python-side plus schema constants.

## Python developer (decision API consumer) — no impact

The root calls (`send`, `send_batch`, `Cancel`, `logger`, `log`, `flush`, `digest`), the `Run`
class, `sc_agent.decidr` and `sc_agent.sitr` are unchanged in this range. `sc_agent.judging`
is additive: import it as `from sc_agent import judging` or `import sc_agent.judging`. No
call-site changes, no reinstall ordering beyond picking up the keychain fix.

---

## Compatibility and migration

- **Upgrading from 0.6.0–0.6.2:** upgrades are additive; the reason to move is the keychain
  bound. No code changes.
- **Upgrading from 0.4.1:** apply the v0.6.0 migration notes — `models` rows, no top-level
  `timeout_secs`, no `laya` block, `provider=` replaced by model configuration — and use the
  restored root calls to get there incrementally.
- **Judging consumers:** call `open_results(tool=…, old_prefix=…)` once, then rely on the
  `result_runs` / `results` / `result_sessions` tables. Old tables are left in place.
- **Template consumers:** regenerate `consumer.py.j2` output; `tool_version` is now required,
  and the client opens one Run per command.
- **Rust:** `sc_agent_log::repository(None)` for the working directory.
- **Python install name:** `pip install sc-decidr`; imports as `sc_agent`. Source builds need
  Rust; wheels for CPython 3.11+ ship for macOS, Linux and Windows in every release archive.

## About these persona sections

sc-agent still has no `user-stories.md` in the SC persona SSOT tree
(`~/github/hendrix/alpha-prime/sc-agent/`), so the sections above follow the audiences the
repository itself documents — CLI operators, Python consumers, decision-API consumers,
generated-consumer template maintainers, judging-tool authors and Rust embedders. That SSOT
gap is tracked here rather than papered over, as in the v0.5.1 and v0.6.0 announcements.
