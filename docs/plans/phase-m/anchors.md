# Anchors - phase-m

Constraints captured during planning. Each anchor is a testable statement written by the orchestrator and approved by the user; the user's verbatim words are kept beneath it as provenance. Every anchor is judged at the planning gate and again at the development gate. Edit `anchors.json`, not this file; this file is rendered.

Intent: `docs/plans/phase-m/intent.md`

| ID | Status | Summary | Stated |
| --- | --- | --- | --- |
| ANC-001 | locked | C01 The decidr model name `jev` must select the newest Jev model | 2026-11-26 |
| ANC-002 | locked | C02 Until SQLite schema 1.0, sc-agent, judge-jev and plan-anchor | 2026-11-26 |
| ANC-003 | locked | C03 When phase j removes a backward-compatible reader, its code  | 2026-11-26 |
| ANC-004 | locked | C04 sc-agent must impose no request input size limit of its own  | 2026-11-26 |
| ANC-005 | locked | C05 In production runs, every logger sc-agent creates by default | 2026-11-26 |
| ANC-006 | locked | C06 sc-agent must not change a logger the caller injects, so tes | 2026-11-26 |
| ANC-007 | retired | C07 Phase j's non-test Rust code, as counted by scripts/gate/rew | 2026-11-26 |
| ANC-008 | locked | C08 In phase-j code, related values passed to several methods mu | 2026-11-26 |
| ANC-009 | locked | C10 The sc-agent model table must accept extra model rows from c | 2026-11-26 |
| ANC-010 | locked | scope rewritten as bead-level signals (arch-ai dec123, Decision 2-3; owner 08:02 item 1) | 2026-11-26 |
| ANC-011 | locked | C14 Every operation the decidr CLI offers must also be callable  | 2026-11-26 |
| ANC-012 | locked | one decision trait, one implementation per wire format | 2026-11-26 |
| ANC-013 | locked | LLM trait, JSON in/out, one impl per wire format | 2026-11-26 |
| ANC-014 | locked | LLM-as-Jev system prompt; luna/haiku config overrides | 2026-11-26 |
| ANC-015 | locked | scope rewritten as bead-level signals (arch-ai dec123, Decision 2-3; owner 08:02 item 1) | 2026-11-26 |
| ANC-016 | locked | logger injection is test-only for derivative tools | 2026-11-26 |
| ANC-017 | locked | no flaky tests | 2026-11-27 |
| ANC-018 | locked | live integration = unit tests run live, manually | 2026-11-27 |
| ANC-019 | locked | Python 3.11+ | 2026-11-27 |
| ANC-020 | locked | no second logger when one is injected | 2026-11-27 |
| ANC-021 | locked | Shared code sits in the lowest layer using it | 2026-11-27 |
| ANC-022 | locked | Local model URL and id come only from config | 2026-11-27 |
| ANC-023 | locked | Session rows go to SQLite, not sessions.jsonl | 2026-11-27 |
| ANC-024 | locked | General log follows sc-observability retention | 2026-11-27 |
| ANC-025 | locked | sc-agent-schema holds structs and SQL text only | 2026-11-27 |
| ANC-026 | locked | scope rewritten as bead-level signals (arch-ai dec123, Decision 2-3; owner 08:02 item 1) | 2026-11-27 |
| ANC-027 | locked | Requests stored once; replies in responses table | 2026-11-27 |
| ANC-028 | locked | Cache key is request sha256 and model, not run_id | 2026-11-27 |
| ANC-029 | locked | --resume lives in sc-llm | 2026-11-27 |
| ANC-030 | locked | Retry and holdoff take provider rules as parameters | 2026-11-27 |
| ANC-031 | locked | Tool results are stored in SQLite | 2026-11-27 |
| ANC-032 | locked | fix stray backslash in scope text | 2026-11-27 |
| ANC-033 | locked | resumed decision session becomes an LLM session | 2026-11-27 |
| ANC-034 | locked | API key goes only to its own provider | 2026-11-28 |
| ANC-035 | locked | code knows local families, config supplies models | 2026-11-28 |

## ANC-001

Anchor: The decidr model name `jev` must select the newest Jev model in sc-agent's model table unless a config file sets another default, so callers get the latest Jev without a code change.

> I want 'jev' to select latest, config can override default.

Said by Rand Lee, planning session; session, 2026-11-26, 2026-11-26. Status: locked. Version 3.

Summary: C01 The decidr model name `jev` must select the newest Jev model

Scope: adds or changes model resolution, the model table or the jev alias in sc-agent or decidr

Deterministic check to pair with the development gate: unit test: resolve("jev") == first Jev row of the date-sorted table; with config default set, == configured id

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-5`: m-5 moves the runner unchanged and consumes the existing model table; it changes no jev default or model-resolution rule; agt-m-7 carries ANC-001.
- `agt-m-4`: m-4 moves the API-shape implementations and changes no model table, model resolution or jev alias; agt-m-7 carries ANC-001.

Beads: anchor `agt-jzag`, plan questions `agt-jzag.1`, dev questions `agt-jzag.2`

Fixtures:
- pass: When no config file sets a default, decidr's `jev` selects the newest Jev model in sc-agent's model table, so callers get the latest Jev without a code change; when a config file sets another default, `jev` uses it.
- fail: The jev alias is pinned in code to jev-2025-06, and a code change is needed to move it.

## ANC-002

Anchor: Until SQLite schema 1.0, sc-agent, judge-jev and plan-anchor must read only the record schema version they write and contain no reader for an older version, so read and write stay in step.

> We need to read what we are writing, no back compat until SQLite 1.0

Said by Rand Lee, planning session; session, 2026-11-26, 2026-11-26. Status: locked. Version 3.

Summary: C02 Until SQLite schema 1.0, sc-agent, judge-jev and plan-anchor

Scope: adds or changes code that reads batch result lines, session rows or run records

Deterministic check to pair with the development gate: `rg -n 'jev-batch-result/1\

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-16`: m-16 executes supplied SQL and checks generic owner/version metadata; it defines no batch-result, session-row or run-record reader. Actual core record SQL belongs to m-20, production storage callers to m-24 and tool record readers to m-11.

Beads: anchor `agt-8y0m`, plan questions `agt-8y0m.1`, dev questions `agt-8y0m.2`

Fixtures:
- pass: Until SQLite schema 1.0, sc-agent, judge-jev and plan-anchor each read only the record schema version they write, error on any other version, and contain no reader for an older version.
- fail: A v1 fallback reader is added so old batch result lines still load.

## ANC-003

Anchor: When a backward-compatible reader is removed, its code and its tests must both be deleted, because backward-compatible reads are baselined later in SQLite.

> remove code & tests, don't just remove. We will baseline backward compatible reads in SQLite.

Said by Rand Lee, planning session; session, 2026-11-26, 2026-11-26. Status: locked. Version 4.

Summary: C03 When phase j removes a backward-compatible reader, its code 

Scope: removes or changes a reader of an earlier record schema version, or its tests

Deterministic check to pair with the development gate: the sprint diff deletes the reader's tests and fixtures; `rg` finds no skip/xfail/#[ignore] mentioning the removed reader

Beads: anchor `agt-tvqh`, plan questions `agt-tvqh.1`, dev questions `agt-tvqh.2`

Fixtures:
- pass: The backward-compatible v1 run-record reader is removed by deleting both its code and its tests; backward-compatible reads are baselined later in SQLite.
- fail: The v1 reader is removed but its tests are kept and marked #[ignore].

## ANC-004

Anchor: sc-agent must impose no request input size limit of its own beyond the selected model's context, so input limits are not over-specified.

> These limits are clearly over-specified. Input is limited by model context.

Said by Rand Lee, planning session; session, 2026-11-26, 2026-11-26. Status: locked. Version 2.

Summary: C04 sc-agent must impose no request input size limit of its own 

Scope: adds or changes a request size check, a record size check or handling of an sc-observability size error

Deterministic check to pair with the development gate: `rg -n '8 \* 1024 \* 1024\

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-11`: This integration sprint does not change request input-size limits.
- `agt-m-16`: m-16 implements generic SQLite operations and scalar conversion, with no request-size check, record-size check or handling of sc-observability size errors.

Beads: anchor `agt-bouw`, plan questions `agt-bouw.1`, dev questions `agt-bouw.2`

Fixtures:
- pass: Requests are sent at any size up to the model's context window; sc-agent adds no byte cap.
- fail: sc-agent rejects any request body over 64 KiB before sending it.

## ANC-005

Anchor: In production runs, every logger sc-agent creates by default, not injected by a caller, must write under the configured log root with a fixed folder and file name, so tools can find the logs.

> I mandated - that all default loggers created in production have root/folder/file naming conventions specified.

Said by Rand Lee, planning session; session 2026-11-26; also memory `owner-logger-mandate`, 2026-11-26. Status: locked. Version 2.

Summary: C05 In production runs, every logger sc-agent creates by default

Scope: adds or changes creation of a default sc-observability Logger in sc-agent, decidr or the client template

Deterministic check to pair with the development gate: test: default_logger(name) path == `<log_root>/logs/<name>.log.jsonl`; session sink path == `<log_root>/sessions/<repo-id>/<role>/<project>/sessions.jsonl`

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-11`: This sprint changes consumer result storage and no default-logger construction/configuration in sc-agent; production calls use its existing default API.
- `agt-m-17`: m-17 does not create a default Logger and leaves default_logger/log_root in legacy; m-24 owns default logger setup.

Beads: anchor `agt-2mm1`, plan questions `agt-2mm1.1`, dev questions `agt-2mm1.2`

Fixtures:
- pass: The default logger writes to <log_root>/sc-agent/general.log, a fixed folder and file name.
- fail: The default logger writes to a temp file with a random name in the working directory.

## ANC-006

Anchor: sc-agent must not change a logger the caller injects, so tests keep control of injected loggers.

> Injected loggers are not changed (this was specifically set for ease of testing)

Said by Rand Lee, planning session; session 2026-11-26; memory `owner-logger-mandate`, 2026-11-26. Status: locked. Version 4.

Summary: C06 sc-agent must not change a logger the caller injects, so tes

Scope: adds or changes how sc-agent handles an injected sc-observability Logger: receiving it, writing to it, or changing its level, sinks, wrapping, flushing or closing

Deterministic check to pair with the development gate: test: Run with injected Logger never calls shutdown/rebuild on it, and its root/sinks are unchanged after close; `rg LoggerBuilder` only on the default path

Beads: anchor `agt-o43c`, plan questions `agt-o43c.1`, dev questions `agt-o43c.2`

Fixtures:
- pass: sc-agent uses an injected logger exactly as the caller gave it and never changes it: it does not alter its level, sinks or flush policy, wrap it, or close it.
- fail: sc-agent sets the injected logger's level to INFO and wraps it in its own sink.

## ANC-007

Anchor: Phase m's non-test Rust code, as counted by scripts/gate/rewrite.py, must total at most 2,590 lines at every sprint end, so the phase stays small.

> 2.5k phase cap is what matters

Said by Rand Lee, planning session; session, 2026-11-26, 2026-11-26. Status: retired. Version 5.

Summary: C07 Phase j's non-test Rust code, as counted by scripts/gate/rew

Scope: adds or changes non-test Rust source in the sc-agent repository

Deterministic check to pair with the development gate: python3 scripts/gate/rewrite.py passes at sprint end with LIMIT = 2590 (non-test Rust lines of the PACKAGES list)

Beads: anchor `agt-ctuj`, plan questions `agt-ctuj.1`, dev questions `agt-ctuj.2`

Fixtures:
- pass: At sprint end scripts/gate/rewrite.py reports 2,540 of 2,590 lines.
- fail: The sprint ends with rewrite.py reporting 2,710 lines against the 2,590 limit.

## ANC-008

Anchor: In sc-agent code, related values passed to several methods must be grouped in one struct that replaces those repeated parameters, so encapsulation is efficient and repeated code stays minimal as the architecture scales.

> Related values are strategically grouped in one struct to remove repeated method parameters, for efficient encapsulation and to minimize repeated code as the architecture scales.

Said by Rand Lee, planning session; session, 2026-11-26, 2026-11-26. Status: locked. Version 3.

Summary: C08 In phase-j code, related values passed to several methods mu

Scope: adds or changes function or method signatures in sc-agent code

Deterministic check to pair with the development gate: review of changed pub fn signatures: no function takes run_id/tool/tool_version/cache/model/provider as separate params

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-5`: m-5 moves existing Run/RunArgs and their signatures unchanged rather than introducing repeated parameters; typed settings and parameter restructuring are carried by agt-m-7 and agt-m-9.
- `agt-m-10`: m-10 has no related parameters repeated across several methods in its stated LlmRun signatures; RunArgs groups run setup.
- `agt-m-11`: This sprint changes external consumer Python result templates/tests and lint configuration, not related parameter sets in sc-agent Rust code.
- `agt-m-8`: This sprint implements the frozen Db/row API bodies without adding or changing the method signatures fixed by m-1.
- `agt-m-13`: m-13 relocates existing data definitions without adding or changing function signatures; m-21 owns the shared parameter-group contract changes.
- `agt-m-14`: m-14 relocates existing helpers and traits with the same signatures; m-21 owns changed shared signatures and grouped call context.
- `agt-m-15`: m-15 relocates the existing config values and injected key resolver without changing signatures; m-22 owns changed configuration call contracts.
- `agt-m-17`: m-17 relocates the existing log/report/discovery functions with unchanged signatures; m-24 owns changed logger/setup call context.

Beads: anchor `agt-jorx`, plan questions `agt-jorx.1`, dev questions `agt-jorx.2`

Fixtures:
- pass: The five methods that took endpoint, model and timeout now take one `ProviderTarget` struct.
- fail: Each new method repeats the same endpoint, model, timeout and retry parameters.

## ANC-009

Anchor: The sc-agent model table must accept extra model rows from config in addition to its hard-coded rows, so a new model works without waiting for a release.

> hard-coded rows will get stale quickly and often

Said by Rand Lee, planning session; PRD D15, owner 2026-11-24, 2026-11-26. Status: locked. Version 2.

Summary: C10 The sc-agent model table must accept extra model rows from c

Scope: adds or changes the model table or model configuration in sc-agent

Deterministic check to pair with the development gate: test: a config file with an extra model row makes `decidr models` list it, and a send with that id resolves

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-15`: m-15 preserves every model row and resolution rule while relocating them; m-22 owns adding configured rows to the model table.

Beads: anchor `agt-1quf`, plan questions `agt-1quf.1`, dev questions `agt-1quf.2`

Fixtures:
- pass: A model row added under [models] in the config file is usable alongside the built-in rows.
- fail: Adding a model requires editing the hard-coded model table and cutting a release.

## ANC-010

Anchor: sc-agent, judge-jev and plan-anchor code must not copy and paste logic between files or tools, so the code base does not grow unnecessarily.

> For years any copy/paste was a big red flag that I was growing the code base unnecessarily.

Said by Rand Lee, planning session; PRD D20, owner 2026-11-24, 2026-11-26. Status: locked. Version 5.

Summary: scope rewritten as bead-level signals (arch-ai dec123, Decision 2-3; owner 08:02 item 1)

Scope: copies, ports or vendors logic from one file, crate or tool into another, adds a helper, parser or function that does the same job as one in another file or tool, or moves such duplicated logic into one shared place, in sc-agent, judge-jev or plan-anchor code

Deterministic check to pair with the development gate: a duplicate-code scan (e.g. jscpd/`rg` of shared helper bodies) across judge-jev and plan-anchor shows no new duplicated block

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-8`: This sprint supplies the new SQLite backend against existing shared SQL/types and copies, ports or vendors no logic or duplicate helper from another file or tool.
- `agt-m-10`: This sprint adds distinct LLM orchestration using existing shared config/log/sender/resend and wire implementations; it copies or duplicates no existing implementation.
- `agt-m-19`: m-19 registers manifests, the lockfile and pinned-kit outputs without copying or moving program logic; m-13/m-14/m-15/m-17 own the actual source relocations.
- `agt-m-16`: m-16 creates the first generic SQLite executor and ports or duplicates no existing executor; m-20 supplies core SQL, while m-24 and m-11 own the storage callers and use this one executor.
- `agt-m-18`: m-18 defines the first generic single-send boundary using the existing ureq library; it copies or ports no legacy Route helper, parser, key policy or retry loop, and m-25 owns the separate production Route handoff and deletion of its network block.

Beads: anchor `agt-43sg`, plan questions `agt-43sg.1`, dev questions `agt-43sg.2`

Fixtures:
- pass: judge-jev and plan-anchor both call the shared client generated from the template.
- fail: plan-anchor gets a copied and pasted version of judge-jev's result parser.

## ANC-011

Anchor: Every operation the decidr CLI offers must also be callable from the sc-agent Python API, so the Python API is never less flexible than the CLI.

> I expect the python api may allow more flexibility than cli, NOT less.

Said by Rand Lee, planning session; phase-a ANC-006 quote, 2026-11-26. Status: locked. Version 3.

Summary: C14 Every operation the decidr CLI offers must also be callable 

Scope: adds, changes or removes a decidr subcommand or a function in the sc-agent Python bindings, or decides that a decidr CLI operation is not offered in the Python API

Deterministic check to pair with the development gate: for each `decidr` subcommand touched in phase j (models, send, batch), a Python binding exists and has a test

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-7`: no sprint in phase m carries this anchor; listed for the owner
- `agt-m-1`: This contract/extraction sprint preserves the existing CLI/Python operations and rewires imports; m-6 owns changes to public operations and full CLI/Python parity.
- `agt-m-2`: This sprint changes only sc-agent-config and no decidr subcommand or Python binding function; m-6 owns public API parity.
- `agt-m-17`: m-17 changes direct imports without adding, removing or changing CLI operations or Python functions; m-6 owns public CLI/Python parity.
- `agt-m-15`: m-15 relocates existing configuration values and injected key resolution, preserving external signatures and only repairing caller imports; it adds, changes or removes no CLI operation or Python binding function. m-6 owns public CLI/Python parity.

Beads: anchor `agt-sa4v`, plan questions `agt-sa4v.1`, dev questions `agt-sa4v.2`

Fixtures:
- pass: Every subcommand the decidr CLI offers, including the new `decidr batch`, is also exposed as a function in the sc-agent Python API, for example `sc_agent.batch()`.
- fail: `decidr cache clear` is added to the CLI with no Python API equivalent.

## ANC-012

Anchor: sc-agent's decision providers must implement one decision trait, with one implementation per wire format (Jev TypeSafe systemone, OpenAI-compatible chat/completions, Anthropic-compatible Messages), and every provider that speaks a wire format must use that format's implementation, so adding a provider needs no new code or hard-coding.

> there should be implementations of the decison trait for jev, openai-sdk, anthropic-sdk and compatible providers.  we will also need a llm-trait or similar to enable json-in/json-out llm behavior for open-ai-sdk, anthropic-sdk and compatible providers.  i.e. all providers w/ compatible api should use the same impelemntation.

Said by Rand Lee, planning session; session, 2026-11-26, 2026-11-26. Status: locked. Version 3.

Summary: one decision trait, one implementation per wire format

Scope: adds or changes decision providers, provider dispatch or the provider table in sc-agent

Deterministic check to pair with the development gate: grep: one decision trait; one impl per wire format; no match on wire strings outside those impls; adding a compatible provider is a config/table row only

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-5`: m-5 moves the runner unchanged and delegates to existing Decision implementations; the wire-format implementation inventory is carried by agt-m-4.
- `agt-m-7`: m-7 changes provider and model configuration rows, not the wire-format Decision implementations; agt-m-4 carries the single implementation per API shape.
- `agt-m-9`: This HTTP transport sprint does not implement decision provider traits; agt-m-4 carries the decision wire-format implementations.
- `agt-m-6`: This sprint wires storage and public surfaces against the unchanged decision-provider dispatch/factories from m-1; it adds no provider table or decision-format implementation.

Beads: anchor `agt-et87`, plan questions `agt-et87.1`, dev questions `agt-et87.2`

Fixtures:
- pass: Decision providers implement the one Decision trait through one implementation per wire format (Jev TypeSafe systemone, OpenAI-compatible, Anthropic-compatible); the new provider is a row naming the OpenAI-compatible wire format and reuses that implementation.
- fail: A dedicated Together decision provider is written that duplicates the OpenAI-compatible request code.

## ANC-013

Anchor: sc-agent must provide an LLM trait for JSON-in/JSON-out calls, with one implementation per wire format (OpenAI-compatible, Anthropic-compatible) shared by every provider speaking that format, so callers reach any LLM through one interface.

> we will also need a llm-trait or similar to enable json-in/json-out llm behavior for open-ai-sdk, anthropic-sdk and compatible providers.  i.e. all providers w/ compatible api should use the same impelemntation.

Said by Rand Lee, planning session; session, 2026-11-26, 2026-11-26. Status: locked. Version 3.

Summary: LLM trait, JSON in/out, one impl per wire format

Scope: adds or changes LLM (non-Jev) calls in sc-agent: the LLM trait, its wire-format implementations, or how a request to an LLM is built, sent or its reply parsed. Caching, storing or keying results is not a change to LLM calls.

Deterministic check to pair with the development gate: grep: one LLM trait with one impl per wire format; decision-over-LLM uses it; test sends JSON and receives schema-valid JSON for each wire format

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-5`: m-5 is the decision runner and adds no non-Jev LLM interface; agt-m-10 carries the shared Llm API.
- `agt-m-9`: m-9 changes retry and holdoff parameters in sc-agent-http; it adds or changes no LLM interface. agt-m-10 carries the shared Llm API.
- `agt-m-6`: This sprint wires recording/history storage and thin public delegation to the fixed LlmRun API, without changing LLM request construction, send or reply parsing; storage changes are explicitly outside this anchor scope.
- `agt-m-18`: m-18 adds a generic standalone HTTP sender and shared transport values; it does not add or change an LLM call, wire-format adapter or LLM reply parser. m-21 and the shape/caller sprints own those contracts and calls.

Beads: anchor `agt-jod5`, plan questions `agt-jod5.1`, dev questions `agt-jod5.2`

Fixtures:
- pass: LLM calls send JSON and receive JSON through the `Llm` trait, which has one OpenAI-compatible and one Anthropic-compatible implementation; the OpenRouter provider uses the shared OpenAI-compatible implementation.
- fail: Each LLM provider gets its own call function with its own JSON request building.

## ANC-014

Anchor: When an LLM answers a decision request in place of Jev, sc-agent must send a built-in default system prompt, and the config settings decidr.luna-system-prompt and decidr.haiku-system-prompt must each override that prompt for their model, so prompts can be tested without code changes.

> make sure config allows settings for decidr.luna-system-prompt and decidr.haiku-system-prompt as alternatives that can be overridden from config when we do more extensive testing w/out code changes.

Said by Rand Lee, planning session; session, 2026-11-26, 2026-11-26. Status: locked. Version 3.

Summary: LLM-as-Jev system prompt; luna/haiku config overrides

Scope: adds or changes how an LLM is prompted to answer a decision request, or the decidr.luna-system-prompt or decidr.haiku-system-prompt config settings

Deterministic check to pair with the development gate: test: request to luna/haiku carries a system message equal to the default; with decidr.luna-system-prompt / decidr.haiku-system-prompt set in config it equals the configured text

Beads: anchor `agt-pahi`, plan questions `agt-pahi.1`, dev questions `agt-pahi.2`

Fixtures:
- pass: Luna answering a decision request gets the built-in system prompt unless decidr.luna-system-prompt overrides it, and Haiku gets it unless decidr.haiku-system-prompt overrides it.
- fail: Make the Haiku decision system prompt a string constant with no config override.

## ANC-015

Anchor: A rule that applies to every decidr-based tool (logging, model resolution and the like) must be specified only in sc-agent's records; a derivative tool's records (judge-jev, plan-anchor and others) must not restate it and give only the tool name and the tool's own behaviour, so each rule has one source.

> judge-jev and plan-anchor simply supply tool name and follow the rules established for all decidr based tools

Said by Rand Lee, planning session; session, 2026-11-26; also: 'same thing for REQ-JEV-0009 (this is sc-agent requirement) and applies to all tools', 2026-11-26. Status: locked. Version 3.

Summary: scope rewritten as bead-level signals (arch-ai dec123, Decision 2-3; owner 08:02 item 1)

Scope: adds or edits a REQ, NFR or ADR record of judge-jev, plan-anchor or another decidr-based tool (e.g. REQ-JEV-*, files under docs/requirements/, docs/nfr/, docs/adr/ or docs/<crate>/requirements/); adds, moves or rewords text about log placement or log root, model resolution, consent, retries or result-line fields in any record; adds or edits an sc-agent record that states a rule for all decidr-based tools

Deterministic check to pair with the development gate: no derivative-tool record states log placement, model resolution, consent, retries or result-line fields; each points to the sc-agent record

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-5`: m-5 changes Rust runner code, not derivative-tool REQ/NFR/ADR records; no record-editing sprint is carried by this move.
- `agt-m-6`: m-6 changes crate imports, workspace membership and release inputs, not derivative-tool REQ/NFR/ADR records; no record-editing sprint is carried by this move.
- `agt-m-7`: m-7 changes configuration code, not derivative-tool REQ/NFR/ADR records; no record-editing sprint is carried by this change.
- `agt-m-8`: m-8 changes core session persistence, not derivative-tool REQ/NFR/ADR records; no record-editing sprint is carried by this change.
- `agt-m-11`: This integration sprint changes no cross-tool requirements or derivative-tool records.
- `agt-m-3`: agt-m-3 moves only sc-agent logging and digest code and changes no REQ, NFR, or ADR records for derivative tools; derivative-record edits are not assigned to agt-m-3.
- `agt-m-1`: This sprint extracts runtime code/contracts and edits no sc-agent or derivative-tool REQ, NFR or ADR record.
- `agt-m-2`: This sprint owns only config crate code/tests and edits no sc-agent or derivative-tool REQ, NFR or ADR record.
- `agt-m-17`: m-17 edits Rust helpers and imports, not REQ/NFR/ADR records; m-11 owns the later derivative-tool migration, including its affected record references.
- `agt-m-0`: m-0 creates empty crates and build/boundary wiring without editing REQ/NFR/ADR records; m-11 owns judge-jev/plan-anchor integration, whose tool-specific records must refer to the shared sc-agent rules.
- `agt-m-16`: m-16 edits only the SQLite crate implementation, tests and manifest; it adds or edits no REQ, NFR or ADR text in sc-agent or any derivative tool.
- `agt-m-18`: m-18 changes HTTP code, shared value declarations, tests and its manifest; it adds or edits no REQ, NFR or ADR text in sc-agent or derivative tools.

Beads: anchor `agt-fokq`, plan questions `agt-fokq.1`, dev questions `agt-fokq.2`

Fixtures:
- pass: judge-jev's records name the tool and its own behaviour and point to sc-agent for the logging rule.
- fail: judge-jev's REQ restates sc-agent's log-root and model-resolution rules in full.

## ANC-016

Anchor: sc-agent's records must define the logger-injection path, and a derivative tool's production code must not use it, only its tests, so production logs always follow sc-agent's default rules.

> judge-jev/plan-anchor and other derivative tools should defer to the default tool rules and not use injection path for production code (test only).

Said by Rand Lee, planning session; session, 2026-11-26, 2026-11-26. Status: locked. Version 3.

Summary: logger injection is test-only for derivative tools

Scope: adds or changes logger injection in sc-agent or a derivative tool: the injection path, its definition in sc-agent's records, or a derivative tool passing its own logger

Deterministic check to pair with the development gate: grep derivative tools' non-test code for logger injection: none; one sc-agent record defines the injection path

Beads: anchor `agt-mww2`, plan questions `agt-mww2.1`, dev questions `agt-mww2.2`

Fixtures:
- pass: sc-agent's REQ defines the logger-injection path; plan-anchor's production code uses the default logger and only its tests inject a logger.
- fail: plan-anchor's CLI injects its own logger in production runs.

## ANC-017

Anchor: sc-agent tests must not depend on races, wall-clock timing, sleeps, event-loop ordering or system load; a test found to depend on one must be redesigned to drive its logic with controlled inputs.

> Flaky tests are prohibited by design. Any flaky test identified (one that relies on a race, timing, sleeps, event-loop ordering or load) must be re-designed to be deterministic by driving the logic with controlled inputs.

Said by Rand Lee, carried forward 2026-11-27 (record clean-up layer 1), 2026-11-27. Status: locked. Version 2.

Summary: no flaky tests

Scope: adds or changes a test under crates/*/tests, crates/*/src test modules, tests/ or crates/sc-agent-py/tests

Deterministic check to pair with the development gate: review changed tests for sleep, wall-clock assertions, poll-until-timeout and unsynchronized thread ordering; a failure-only backstop that fails with captured output is allowed

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-0`: m-0 adds empty crates, boundary records and a CI lint step; it adds or changes no test.
- `agt-m-11`: This sprint edits external consumer Python tests and only runs existing sc-agent unit tests; it changes no test under this anchor's sc-agent crate/test paths. The global no-flaky rule still applies.

Beads: anchor `agt-lnby`, plan questions `agt-lnby.1`, dev questions `agt-lnby.2`

Fixtures:
- pass: The new holdoff test drives its deadline with an injected clock and an explicit channel handshake.
- fail: The test sleeps 200 ms and then asserts the worker has finished.

## ANC-018

Anchor: sc-agent's integration tests must be its unit tests run against live agents, triggered manually.

> I expect integration tests to be build as unit tests (ideally tests that already exist using mocks).  they are simply run w/ live agents and triggered manually.

Said by Rand Lee, carried forward 2026-11-27 (record clean-up layer 1), 2026-11-27. Status: locked. Version 5.

Summary: live integration = unit tests run live, manually

Scope: adds or changes a test run against live agents, the selection of tests for live runs, or what triggers a live test run (for example a CI workflow job)

Deterministic check to pair with the development gate: grep .github/workflows for live-provider test jobs triggered on push, pull_request or schedule; each live test name matches an existing mocked unit test

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-0`: m-0's only CI change is a static sc-lint boundary job; it adds no live-provider test, live-run selection or workflow_dispatch job.
- `agt-m-10`: m-10 adds LLM and resume tests but changes no live-agent integration run; agt-m-11 carries that run.

Beads: anchor `agt-y7m6`, plan questions `agt-y7m6.1`, dev questions `agt-y7m6.2`

Fixtures:
- pass: The live job reruns the existing unit tests against real providers and is started with workflow_dispatch only.
- fail: A new live_integration suite runs on every pull request.

## ANC-019

Anchor: sc-agent must require Python 3.11 or newer.

> sc-agent, judge-jev, prompt-anchor all must be 3.11+

Said by Rand Lee, carried forward 2026-11-27 (record clean-up layer 1), 2026-11-27. Status: locked. Version 3.

Summary: Python 3.11+

Scope: edits pyproject.toml requires-python, Python version checks, CI Python matrices or script interpreter guards

Deterministic check to pair with the development gate: grep requires-python in every sc-agent pyproject.toml reads >=3.11

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-0`: m-0 does not edit requires-python, Python version checks, CI Python matrices or interpreter guards; its python3 commands only run the sc-lint bootstrap and the gate script.
- `agt-m-11`: requires-python is already >=3.11 (crates/sc-agent-py/pyproject.toml:11); m-11 changes no Python version, check or matrix.

Beads: anchor `agt-e0lk`, plan questions `agt-e0lk.1`, dev questions `agt-e0lk.2`

Fixtures:
- pass: pyproject.toml sets requires-python = ">=3.11".
- fail: The wheel now supports Python 3.9.

## ANC-020

Anchor: When a caller passes its own sc_observability Logger into an sc-agent wheel call, sc-agent must not build a second Logger for that log.

> we created a oversized set of sprints expressly to normalize config and logging around sc-observability logger (injected).  why do you keep adding more loggers to the design? ... add a new anchor banning python_logger ... lock this

Said by Rand Lee, carried forward 2026-11-27 (record clean-up layer 1), 2026-11-27. Status: locked. Version 3.

Summary: no second logger when one is injected

Scope: adds or changes, in crates/sc-agent-py, a wheel call that accepts a caller's sc_observability Logger (general_log=, session_log=) or the code that builds a Logger on such a call's path; moving that code unchanged or only editing imports does not add or change it

Deterministic check to pair with the development gate: no LoggerBuilder call in crates/sc-agent-py runs on a path where the caller supplied a logger

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-8`: m-8 changes session storage assertions but no injected general Logger construction path; agt-m-6 carries unchanged wheel logger wiring.

Beads: anchor `agt-g3pq`, plan questions `agt-g3pq.1`, dev questions `agt-g3pq.2`

Fixtures:
- pass: When general_log= is given, the wheel writes to that logger and builds no other.
- fail: The wheel builds its own Logger with LoggerBuilder even when the caller passed session_log=.

## ANC-021

Anchor: Every phase-m sprint bead names the crate and layer each change lands in, and that layer is the lowest layer whose crates all use the change.

> You need to be able to push shared methods down and move differences up

Said by Rand Lee, phase-m planning session, 2026-11-27; layer rule of ADR-SAG-0004 v0.5.0, 2026-11-27. Status: locked. Version 2.

Summary: Shared code sits in the lowest layer using it

Scope: adds or changes code in any crate under crates/

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-11`: The consumer result changes live in external Python tool template/test trees, not Rust crates under crates/; m-6 owns the sc-agent runtime crate changes.
- `agt-m-19`: Owner 2026-11-28: "Keep necessary file"; m-19 adds only crates/sc-agent-py/build.rs, build-time macOS link args for the extension module, no runtime code.

Beads: anchor `agt-s6th`, plan questions `agt-s6th.1`, dev questions `agt-s6th.2`

Fixtures:
- pass: The bead puts the retry helper in sc-agent-types, layer 1, because both sc-anthropic and sc-openai use it.
- fail: The bead puts a helper used by both providers in sc-openai and copies it into sc-anthropic.

## ANC-022

Anchor: sc-agent's providers and models must be seeded in code as default data, and configuration must be able to add a provider or a model and to override any seeded one, including what the short names `jev`, `haiku` and `luna` resolve to.

> It is not a violation to have default providers, models seeded in code. Config supplied is an extensibility requirement. Config must also be able to override the default 'jev', 'haiku', 'luna' models/providers.

Said by Rand Lee, phase-m planning session, 2026-11-27, 2026-11-27. Status: locked. Version 4.

Summary: Local model URL and id come only from config

Scope: adds or changes the providers or models seeded in code, provider or model configuration, or what a short model name such as jev, haiku or luna resolves to; moving that code unchanged is not adding or changing it

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-5`: m-5 consumes model resolution unchanged and defines no local-model row, URL or id; agt-m-7 carries local-model configuration.
- `agt-m-4`: m-4 moves the API-shape implementations and adds no model row, local-model URL or model id; agt-m-7 carries local-model configuration.
- `agt-m-10`: This sprint consumes fixed Selected/config interfaces and changes no provider/model seeds, configuration rows or overlay rules; m-2 implements those.
- `agt-m-11`: This sprint migrates consumer result persistence and changes no provider/model seeds, catalog or configuration overlay behavior.
- `agt-m-15`: m-15 moves the seeded rows unchanged, which the anchor scope excludes; m-22 owns configurable provider/model additions and overrides.

Beads: anchor `agt-czru`, plan questions `agt-czru.1`, dev questions `agt-czru.2`

Fixtures:
- pass: Providers and models, including jev, haiku and luna, are seeded in code as default rows, and a configuration file can add a new provider or model and override any seeded row, including what jev, haiku and luna resolve to.
- fail: All providers and models seeded in code are removed; providers and models come only from configuration.
- fail: Make the seeded jev, haiku and luna rows fixed in code and ignore any configuration entry that tries to override them.

## ANC-023

Anchor: sc-agent writes each session row to the repository's SQLite database through `sc-agent-sqlite`; no code writes `sessions.jsonl`.

> I want session logs written to SQLite, jsonl was just a quick item for mvp

Said by Rand Lee, phase-m planning session, 2026-11-27, 2026-11-27. Status: locked. Version 3.

Summary: Session rows go to SQLite, not sessions.jsonl

Scope: adds or changes the behavior of code that writes session rows or writes `sessions.jsonl`; moving code unchanged is not a change

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-3`: agt-m-3 only extracts the existing JSONL session-row writer unchanged; agt-m-8 owns replacing that writer with SQLite persistence and removing sessions.jsonl.
- `agt-m-10`: This sprint implements LLM orchestration using injected recording callbacks and changes no persistence backend; m-6 supplies the actual SQLite writer composition.
- `agt-m-1`: This sprint relocates the existing session writer without changing its behavior, which the anchor scope explicitly excludes; m-6 changes that writer to SQLite.

Beads: anchor `agt-rdga`, plan questions `agt-rdga.1`, dev questions `agt-rdga.2`

Fixtures:
- pass: Session rows are inserted through sc-agent-sqlite into the repository database, and sessions.jsonl is no longer written.
- fail: Each session is appended to sessions.jsonl as before.

## ANC-024

Anchor: The general log is written through sc-observability under its rotation and deletion policy; sc-agent adds no retention rule of its own.

> general logs follow sc-obs rotation/deletion guidelines

Said by Rand Lee, phase-m planning session, 2026-11-27, 2026-11-27. Status: locked. Version 3.

Summary: General log follows sc-observability retention

Scope: adds or changes general-log writing, rotation or deletion

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-10`: m-10 changes no general log rotation or deletion policy; the existing sc-observability policy remains in force.

Beads: anchor `agt-69i3`, plan questions `agt-69i3.1`, dev questions `agt-69i3.2`

Fixtures:
- pass: sc-agent writes the general log through sc-observability and leaves its rotation, deletion and retention to sc-observability's policy, adding no rule of its own.
- fail: sc-agent deletes general logs older than 7 days with its own cleanup task.

## ANC-025

Anchor: `sc-agent-schema` contains only struct definitions, literal SQL text and convenience methods on those structs; it has no SQLite dependency and no upgrade code.

> I consider schema to hold schema (structs and literal sql text) only. Exceptions would be extension convenience methods/transforms and schema versioning/upgrade code.

Said by Rand Lee, phase-m planning session, 2026-11-27; Rand, 2026-11-27 23:44, on this candidate: "6. Remove upgrade", 2026-11-27. Status: locked. Version 2.

Summary: sc-agent-schema holds structs and SQL text only

Scope: adds or changes any file under crates/sc-agent-schema

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-2`: This sprint edits only sc-agent-config and changes no sc-agent-schema code, SQL or upgrade implementation.
- `agt-m-8`: This sprint implements Db in sc-agent-sqlite against the frozen schema contract and changes no code inside sc-agent-schema.
- `agt-m-6`: This sprint changes no file under crates/sc-agent-schema; it consumes the fixed row types and existing schema/backend APIs.
- `agt-m-14`: m-14 changes sc-agent-types and caller imports, not files under sc-agent-schema; m-13 and m-20 own the schema content.
- `agt-m-17`: m-17 moves general logging and discovery and removes reciprocal grants in boundaries/sc-agent-schema/sc-agent-schema.toml; it changes no file under crates/sc-agent-schema, whose structs, SQL and dependency restrictions belong to m-13/m-20.
- `agt-m-16`: m-16 implements the SQLite executor and edits only its crate and reciprocal boundary manifests; it changes no file under crates/sc-agent-schema, whose content and dependency restrictions are owned by m-13/m-20.

Beads: anchor `agt-3fwl`, plan questions `agt-3fwl.1`, dev questions `agt-3fwl.2`

Fixtures:
- pass: sc-agent-schema adds the `Session` struct and its CREATE TABLE text, with no rusqlite dependency.
- fail: sc-agent-schema gains a rusqlite dependency and a migrate_v1_to_v2 function.

## ANC-026

Anchor: Every core table's SQL is defined in `sc-agent-schema` and nowhere else.

> SQLite schema is in sc-agent-schema.

Said by Rand Lee, phase-m planning session, 2026-11-27, 2026-11-27. Status: locked. Version 3.

Summary: scope rewritten as bead-level signals (arch-ai dec123, Decision 2-3; owner 08:02 item 1)

Scope: adds or edits CREATE TABLE, ALTER TABLE or CREATE INDEX SQL, or a migration file, in any crate; adds or changes a core table (e.g. sessions, responses) or its SQL in crates/sc-agent-schema; adds SQLite storage code (e.g. sc-agent-sqlite) that creates or alters tables

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-7`: m-7 defines provider and model configuration rows, not SQL tables; agt-m-8 carries core SQL ownership in sc-agent-schema.
- `agt-m-3`: agt-m-3 moves logging and digest code but adds or changes no table SQL; agt-m-8 owns the schema definitions.
- `agt-m-0`: This sprint creates empty crate skeletons and changes no SQL, migration or table-creating storage implementation.
- `agt-m-10`: This sprint changes only sc-llm call/history orchestration and changes no table SQL, migration or SQLite backend schema code.
- `agt-m-2`: This sprint edits only config code and no core SQL or table definitions; m-1 fixes core SQL and m-8 implements its Db backend.
- `agt-m-6`: This sprint consumes existing Db/schema APIs and changes no table, DDL, index, migration or table-creation implementation; core SQL stays in the m-1 schema contract.
- `agt-m-13`: m-13 moves existing value types and introduces no table, DDL or SQLite storage code; m-20 owns the core SQL defined by ADR-SAG-0023.
- `agt-m-16`: m-16 executes caller-supplied SQL and defines no core table, index or migration; m-20 owns all core-table SQL in sc-agent-schema and m-24 invokes that SQL.
- `agt-m-19`: m-19 changes Cargo manifests, lockfile, boundary and release registration only, with no table/index/migration SQL or table-creating storage code; m-20 owns core SQL in sc-agent-schema and m-16 executes caller-supplied SQL.

Beads: anchor `agt-lw7b`, plan questions `agt-lw7b.1`, dev questions `agt-lw7b.2`

Fixtures:
- pass: The responses table's CREATE TABLE text is added in sc-agent-schema and used from there.
- fail: sc-agent-sqlite defines its own CREATE TABLE for sessions.

## ANC-027

Anchor: The session schema must store each request once in `messages`, keyed by sha256, with each model reply as a row in `responses` that references it.

> We likely want message+sha256 and response+model in separate tables as this is one->many

Said by Rand Lee, phase-m planning session, 2026-11-27, 2026-11-27. Status: locked. Version 3.

Summary: Requests stored once; replies in responses table

Scope: adds or changes the session tables or code that stores a request or a model reply

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-3`: agt-m-3 only extracts the existing JSONL session-row writer unchanged; agt-m-8 owns the messages and responses schema and persistence.
- `agt-m-11`: This sprint changes only consumer-derived result tables and references existing core sessions; it changes no core messages/responses schema or writer.
- `agt-m-10`: This sprint consumes typed message/response records through callbacks and defines no tables; m-1 owns core SQL and m-8 implements persistence.

Beads: anchor `agt-kkrv`, plan questions `agt-kkrv.1`, dev questions `agt-kkrv.2`

Fixtures:
- pass: A repeated request is stored once in messages by sha256, and each reply is a responses row referencing it.
- fail: Each session row stores the full request text alongside its single reply.

## ANC-028

Anchor: A cache hit is decided by the request sha256 and the model alone; `run_id` is not part of the cache key.

> run-id has nothing to do with caching. run is a collection of queries of which some may be cached (if caching enabled)

Said by Rand Lee, phase-m planning session, 2026-11-27, 2026-11-27. Status: locked. Version 3.

Summary: Cache key is request sha256 and model, not run_id

Scope: adds or changes the result cache or how a cache hit is decided

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-10`: This sprint does not change cache-key definition; agt-m-8 carries the session cache.
- `agt-m-3`: agt-m-3 extracts the existing session-row writer and does not change cache behavior; agt-m-8 owns the cache key and lookup.
- `agt-m-2`: This sprint changes config resolution/preflight/policy data and changes no cache identity or cache lookup implementation.

Beads: anchor `agt-0fau`, plan questions `agt-0fau.1`, dev questions `agt-0fau.2`

Fixtures:
- pass: The cache is looked up by (request_sha256, model) only.
- fail: The cache key includes run_id, so a new run never hits the cache.

## ANC-029

Anchor: `--resume` is implemented in `sc-llm`.

> Refers to sc-llm behavior. —resume on decision session would convert it to llm-session

Said by Rand Lee, phase-m planning session, 2026-11-27, 2026-11-27. Status: locked. Version 3.

Summary: --resume lives in sc-llm

Scope: adds or changes --resume or session resumption

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-8`: This sprint implements generic SQLite row/history lookup, not --resume logic or dispatch; m-10 implements resume and m-6 wires its public runtime.

Beads: anchor `agt-x65j`, plan questions `agt-x65j.1`, dev questions `agt-x65j.2`

Fixtures:
- pass: `--resume` is implemented in sc-llm.
- fail: `--resume` is implemented in sc-decision-runner.

## ANC-030

Anchor: Retry and holdoff code must take its waits, limits and busy and quota rules as parameters from the calling layer and contain no provider name, host or status-code table.

> retry and holdoff are pushed down as far as possible w/ info/data patameterized coming from implementation.

Said by Rand Lee, phase-m planning session, 2026-11-27, 2026-11-27. Status: locked. Version 4.

Summary: Retry and holdoff take provider rules as parameters

Scope: adds or changes retry, resend, backoff or holdoff code

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-4`: agt-m-4 moves the existing resend and holdoff behavior unchanged; agt-m-9 owns parameterized waits, limits, and busy/quota rules.
- `agt-m-18`: m-18 sends once and defines SendContext without retry, resend, backoff or holdoff code; m-21 owns retry policy and m-25 installs that policy in the production transport handoff.

Beads: anchor `agt-2sum`, plan questions `agt-2sum.1`, dev questions `agt-2sum.2`

Fixtures:
- pass: The retry helper takes its waits, limits and busy and quota rules as parameters from the provider crate and contains no provider name, host or status-code table.
- fail: The retry helper hard-codes 429 and 529 handling for api.anthropic.com.

## ANC-031

Anchor: judge-jev, plan-anchor and every other sc-agent-based tool must store their results in the repository's SQLite database, not in JSON or JSONL result files.

> At the end of the day, I want all the 'results' from plan-anchor, judge-jev or any other app to save data to SQLite.

Said by Rand Lee, phase-m planning session, 2026-11-27, 2026-11-27. Status: locked. Version 4.

Summary: Tool results are stored in SQLite

Scope: adds or changes how judge-jev, plan-anchor or another sc-agent-based tool stores results

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-3`: agt-m-3 only extracts the existing session JSONL writer; no sprint in phase m carries ANC-031 derivative-tool result storage, so this anchor remains listed for the owner.
- `agt-m-1`: This sprint owns core runtime/schema contracts, not derivative-tool result storage; m-11 migrates both actual consumer result readers and writers.
- `agt-m-8`: This sprint supplies generic Db/schema-registration operations and edits no derivative-tool result reader or writer; m-11 migrates those actual consumers.
- `agt-m-10`: This sprint implements core LLM call/history orchestration and changes no derivative-tool result storage; m-11 migrates both consumer result readers and writers.
- `agt-m-17`: m-17 moves general logging and discovery without changing derivative-tool result storage; m-11 owns consumer SQLite result migration.
- `agt-m-13`: m-13 relocates existing value types and changes no tool result writer; m-11 owns consumer result storage, m-24 the sc-agent production sink and m-20 the core schema.
- `agt-m-19`: m-19 changes build/release metadata, not tool result persistence; m-11 owns consumer result storage, m-24 the sc-agent production sink and m-20 the core schema.
- `agt-m-16`: m-16 implements the generic SQLite executor, not tool result writers; m-11 owns consumer result storage, m-24 the sc-agent production sink and m-20 the core schema.

Beads: anchor `agt-yz3r`, plan questions `agt-yz3r.1`, dev questions `agt-yz3r.2`

Fixtures:
- pass: judge-jev, plan-anchor and the other sc-agent-based tools write their results to the repository SQLite database instead of JSON or JSONL result files.
- fail: Change plan-anchor so it writes each gate run to anchor-runs/<run>.json as its result store.

## ANC-032

Anchor: Each tool's tables carry their own schema version, independent of the core schema version; no table definition is in the wheel crate `sc-agent-py`.

> Also schema is not encoded at individual wheel layer. Schema is versioned for app tables independently.

Said by Rand Lee, phase-m planning session, 2026-11-27, 2026-11-27. Status: locked. Version 6.

Summary: fix stray backslash in scope text

Scope: adds or edits CREATE TABLE or ALTER TABLE SQL, a migration, or a schema-version constant or column for a tool's tables (judge-jev, plan-anchor or another tool); states or changes how a tool's tables are versioned relative to the core schema version; adds or edits SQL, table definitions or schema-version code in crates/sc-agent-py. A change only to core tables or the core schema version, touching no tool's table and not crates/sc-agent-py, is out of scope

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-7`: m-7 repoints provider_keys and defines no wheel SQL tables or tool schema versions; agt-m-8 carries core-versus-tool schema ownership and versions.
- `agt-m-3`: m-3 defines no table and no schema version and does not touch crates/sc-agent-py; agt-m-8 carries tool schema ownership and versions.
- `agt-m-2`: This sprint changes only configuration resolution and no table definition, schema version or wheel code.
- `agt-m-10`: This sprint defines no SQL table or schema version and changes no wheel code; m-11 owns consumer schemas and m-6 the Database binding.
- `agt-m-16`: m-16 executes caller-supplied registration SQL against a supplied owner/version; it defines no tool-table SQL, migration or version constant and edits no Python-wheel SQL. m-11 owns tool-table definitions/version declarations, while m-20 owns the core catalog SQL.

Beads: anchor `agt-ws1i`, plan questions `agt-ws1i.1`, dev questions `agt-ws1i.2`

Fixtures:
- pass: Give judge-jev's tables their own schema version, separate from the core schema version, and define them in the judge-jev crate, not in sc-agent-py.
- fail: sc-agent-py defines the judge-jev result table and versions it with the core schema.

## ANC-033

Anchor: Resuming a decision session with `--resume` continues that session as an LLM session.

> —resume on decision session would convert it to llm-session

Said by Rand Lee, phase-m planning session, 2026-11-27; split from ANC-029 by arch-ai 2026-11-28 because the tuner found two duties; owner review pending, 2026-11-27. Status: locked. Version 2.

Summary: resumed decision session becomes an LLM session

Scope: adds or changes --resume or session resumption

Beads: anchor `agt-kkxs`, plan questions `agt-kkxs.1`, dev questions `agt-kkxs.2`

Fixtures:
- pass: Running `--resume` on a decision session continues it as an LLM session.
- fail: Running `--resume` on a decision session continues it as a decision session.

## ANC-034

Anchor: An API key must be sent only to the provider it is configured for; a model moved to another provider must use that provider's key.

> No key leakage allowed.

Said by Rand Lee, phase-m planning session; Rand 2026-11-28 08:29, approved 09:16, 2026-11-28. Status: locked. Version 2.

Summary: API key goes only to its own provider

Scope: adds or changes which API key is sent with a request to a provider, how a provider's key is configured or looked up, or moves a model to another provider

Excluded from (not judged; the cell passes as `excluded`):
- `agt-m-15`: m-15 moves the injected key resolver without changing key lookup or provider selection; m-22 owns changed provider/credential binding and m-25 its send-path integration.
- `agt-m-18`: m-18 transmits the endpoint/key pair already supplied in Target and preserves that pair without provider selection or model reassignment; m-22 owns the configured provider-to-key association and m-25 wires that preflight into production calls.

Beads: anchor `agt-r144`, plan questions `agt-r144.1`, dev questions `None`

Fixtures:
- pass: A model moved from provider A to provider B is sent with provider B's configured API key, and provider A's key is never sent to provider B.
- fail: A model moved from provider A to provider B keeps sending provider A's API key.

## ANC-035

Anchor: Code must name the local model families `laya` and `decider` and no specific local model; which models are available, their model strings, and any host or port other than a family's default must come from configuration.

> laya/decider are not specific models, they are model families rust knows about.

Said by Rand Lee, phase-m planning session; Rand 2026-11-28 08:45, approved 09:16, 2026-11-28. Status: locked. Version 2.

Summary: code knows local families, config supplies models

Scope: adds or changes code or seeded data that names a local model family (laya, decider) or a local model, or sets where a local model's model string, host or port comes from

Beads: anchor `agt-um8f`, plan questions `agt-um8f.1`, dev questions `None`

Fixtures:
- pass: Code names only the local model families laya and decider; the available local models, their model strings, and any non-default host or port are read from configuration.
- fail: Code hard-codes the local model decider-4b-v2.1 and its model string.
