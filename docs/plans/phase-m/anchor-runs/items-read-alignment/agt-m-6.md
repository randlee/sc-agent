m-6: public runtime integration

Integrate config, SQLite and LLM boundary implementations into production Run/LLM/log composition and thin installed surfaces.

## Deliverables
1. M6-1 Switch core session writer/readers to actual SQLite, retaining atomic rows, cache/model identity and run links for decision and LLM.
2. M6-2 Supply real Db history/recording callbacks, expose public decision-to-LLM resume and the thin Python Database API.
3. M6-3 Integrate configured model/provider/credential/timeouts/policy/default prompts once for both callers; installed CLI/wheel remain equivalent and thin.
4. M6-4 Verify public features through the real composition with controlled external inputs; update corresponding public documentation/fixtures only when the contract actually changes.

## This Sprint Does Not Close
Tool-owned derived result migration and both external consumer suites close in m-11, whose required installed Database API is produced here.

Compose the three completed crate implementations into the real public runtime. This integration is required by their common production writer/call contexts, not an unrelated phase-end checkpoint. m-22 supplies typed selection/policy/preflight, including configuration-added model rows beyond the seeded table; m-16/m-24 supplies real Db; m-10 supplies call/resume. This sprint alone owns later shared entrypoint/binding/module registration and manifest/lock wiring.

Replace the moved baseline writer and all core-session readers with typed SQLite rows atomically; remove the JSONL writer/global lock, each backward-compatible reader and the tests/fixtures for that deleted reader. Non-resume session readers accept only the current schema written by the session writer. Use the one repository database independently of diagnostic log root. Write session rows and response links only for successful calls and cache hits; failed calls write no session row and their errors go to the general log. Record the run start at Rust Run creation; only successful command finalization writes the run_ends record after the last entry and tool results commit, including an empty successful run. Aborted finalization leaves it absent. Resume uses current-schema lookup and m-10 orchestration, writes a new immutable LLM response carrying the full conversation and leaves the original decision history unchanged. No second raw-reply store.

Bind Database as thin open/register_schema/execute/query delegation to the SQLite adapter, using typed Statement and UpgradeStep data. It contains no tool DDL, version constants, upgrade steps or per-tool Rust crate. CLI --resume and equivalent Python methods delegate to the same library function. Shared setup owns discovery, doctor/catalog and option/worker precedence; surfaces only parse/marshal/format/callback-convert. Default-created production loggers use common setup's configured log root and fixed logs/<service>.log.jsonl path; caller-injected instances and their configuration remain unchanged. Decision and LLM use the same preflight/timeout/policy/cancel/holdoffs; no layer-3 peer import. Preserve the shared baseline report/after_failure adapter rather than new per-surface conversion.

Every operation the decidr CLI offers is callable from the Python API; installed parity tests cover equivalent values/errors for doctor/models/decision/batch/plain LLM/resume and every other CLI operation. Controlled outgoing request tests verify built-in prompts and both decidr.luna-system-prompt/decidr.haiku-system-prompt overrides. Before any send, preflight attaches only the selected destination provider's configured key; moving a model to another provider uses that new provider's key, never the old key. Scripted clock/wait/send interleavings prove exact Retry-After, fallback jitter, exhaustion and shared deadline extension with locks released before waits. No observed cancellation may deliver later success/retry. Tests use deterministic controlled inputs, never sleep, real timing, races or event-loop ordering.

Retain release/version generation and all current error/signature/dependency guards, updating only directly changed public docs/fixtures without golden regeneration to force green. Use the approved per-crate reporting/limit policy and preserve constants-only/data, dependency, error and signature guards. Retire a remaining guard only after its replacement proves the same required check.

Architectural placement: schema tier1, contracts tier2, flat config/sqlite/log/http tier3, wire shapes tier4, decision-runner/sc-llm tier5, decidr/Python wheel tier6. sitr remains the separate stack in ADR-SAG-0004. Tier-6 roots construct concrete SQLite adapters and inject both types-owned ports; log never opens SQLite or imports config.

Both real callers resolve configuration-added providers/models and overrides of every seed, including jev, haiku and luna, through that same config path; tests exercise the resulting outgoing destination/model.

Through the real writer, a request is inserted once into messages keyed by sha256 and each model reply references it from responses; test one request sent to two models.

Real cache lookup uses only request sha256 and model, never run_id; the same request/model in a new run reuses the result and creates only its new cached run link.

For local selection, code recognizes only the laya and decider families; available models and their model strings, plus any host/port other than a family default, come from configuration. The luna/haiku prompt aliases are not concrete local model IDs.

Each caller passes waits, limits and busy/quota rules as resolved data to the shared retry/holdoff code; that code contains no provider name, host or status-code table.

Wiring passes settings as RunArgs/Selected, cancellation-attempt-deadline state as SendContext, and session access as the two injected ports, rather than repeating each collection as parallel helper arguments.

decidr::main and PyRun::new construct the SQLite writer/reader for the one existing repository path and inject them; sc-agent-log receives ready values and ports, never a concrete peer adapter. No core session path writes sessions.jsonl.

These composed-runtime checks are unit tests with controlled inputs; m-11 manually runs the same unit tests against live agents for integration, rather than maintaining a separate integration-test suite.

The composed caller check verifies that jev selects the newest Jev model from the table by default, and that a configuration-file default overrides it, through both public entrypoints.

General log writes remain through the shared sc-observability logger and its rotation/deletion policy; sc-agent introduces no general-log retention rule while switching session storage to SQLite.

Expose separate SessionLogReader and Database wheel objects. The reader offers read-only query with bound values and expected versions, plus typed session-by-id/run-by-id decoding of schema-owned projections. It has no execute/upgrade/cache method; cache stays on Run's writer port. Database.open uses the Run's resolved repository context and existing controls. register_schema(owner, version, ddl, upgrades=...) delegates catalog/version handling and ordered tool steps to m-24; new stores install current DDL directly, no path means typed refusal/no mutation, and no old-version reader is added. Each step and its version update are atomic. SQL/table/version data belongs in the Python tool package.

The root's successful-completion path records run end only after the consumer has committed its derived records. Error/cancel cleanup does not create an end marker; the typed completion outcome is explicit at the shared lifecycle boundary, including Python typed-error returns. All public methods keep the shared tagged-result error contract; no new error type or exception path.

Proposed Python call shape (each returned tagged result is checked before continuing):
```python
opened = Database.open(run)
if not opened.ok:
    return opened
db = opened.value
registered = db.register_schema(
    owner="judge-jev", version="0.2.0",
    ddl=[Statement("CREATE TABLE quality_results (run_id TEXT NOT NULL REFERENCES runs(run_id), session_id TEXT, score REAL, explanation TEXT)", [])],
    upgrades=[UpgradeStep("0.1.0", "0.2.0", [
        Statement("ALTER TABLE quality_results ADD COLUMN explanation TEXT", [])
    ])],
)
if not registered.ok:
    return registered
# execute/query use this tool's current schema; the adapter updates schema_versions.
```
These example versions belong to the tool, not the core. Before 1.0, tools use explicit forward steps; no implicit drop/recreate fallback. Readers inspect only current converted rows; they never parse an older schema. ANC-002 remains true, ANC-003 is not triggered because no compatibility reader is introduced. The core's registration has no upgrade steps before 1.0. m-24 owns the generic registration implementation; this binding only marshals typed inputs/results.

## Acceptance Criteria
req:phase-m public runtime — installed CLI and wheel agree on decision/send_batch, catalog/doctor, plain LLM and resume values/errors. Both actual caller compositions prove configured additions/reassignment, credential destination safety, timeout precedence, default and both overridden prompts, retry/auth/quota precedence/exhaustion and cancellation. Real SQLite proves persisted decision/LLM outcomes, cache hit without send, runs/links and a public decision-to-LLM continuation with unchanged original conversation and a new stored LLM continuation. Missing/unsupported history sends nothing. Thin Database exposes actual open/register_schema/execute/query without tool SQL in the binding. Shared default/injected logger remains one instance with original error retained when recording fails. Full workspace validation and installed public procedures pass.

## Validation
- cargo test --workspace --all-features
- cargo fmt --check --all
- cargo clippy --workspace --all-targets --all-features -- -D warnings
- sc-lint lint sc-boundary --config sc-lint.toml
- python3 scripts/gate/rewrite.py while retained

req:REQ-SAG-0005 — a controlled authentication failure (401) writes no session row or response link and reports its error through the general log.
 Installed wheel tests prove separate read-only and writer objects, typed session/run views, current-version tool registration and the supplied forward-step example, including no-path/rollback refusal. Successful finalization has an end only after derived-record commits; aborted finalization has none.

Authorized seven-sprint recut, arch-ai via ai-lead 01M8HYN26C5MD2FH9HFDQKPP16. Live beads govern; old exported files are projections. No implementation completion is claimed by this plan edit.
Future-wave planning scope, not an executable sprint: decisions-1438 requires a crate re-cut in its own wave and its own plan-review bead. Preserve this scope; no implementation completion is claimed. Current qa-2 covers m-13..m-18 only.

Metadata:
{
  "adrs": [
    "ADR-SAG-0004",
    "ADR-SAG-0019",
    "ADR-SAG-0021",
    "ADR-SAG-0023"
  ],
  "branch": "sprint/m-6-remove-core",
  "closure_type": "integration",
  "difficulty": "hard",
  "implementation_baseline": "69ebb1dd",
  "layer": 6,
  "model_class": "",
  "must_follow": [
    "agt-m-22",
    "agt-m-24",
    "agt-m-25",
    "agt-m-10"
  ],
  "owned_paths": [
    "Cargo.toml",
    "Cargo.lock",
    "crates/sc-agent-log/",
    "crates/sc-decision-runner/",
    "crates/sc-llm/",
    "crates/decidr/",
    "crates/sitr/",
    "crates/sc-agent-py/",
    "tests/contract/",
    "release/publish-artifacts.toml",
    "release/sc-publish-consumer-input.json",
    "scripts/gate/rewrite.py",
    "boundaries/"
  ],
  "parallel_safe": [],
  "phase": "m",
  "pr_target": "sprint/m-10-llm",
  "relation": "must_follow",
  "release_train": "",
  "requirements": [
    "REQ-SAG-0001",
    "REQ-SAG-0002",
    "REQ-SAG-0003",
    "REQ-SAG-0004",
    "REQ-SAG-0005",
    "REQ-SAG-0007",
    "REQ-SAG-0008",
    "REQ-SAG-0010",
    "REQ-SAG-0011",
    "REQ-SAG-0016",
    "REQ-SAG-0017",
    "REQ-SAG-0018",
    "REQ-SAG-0019",
    "REQ-SAG-0020",
    "REQ-SAG-0021",
    "REQ-SAG-0102",
    "REQ-SAG-0103",
    "REQ-SAG-0401",
    "REQ-SAG-0501",
    "REQ-SAG-0503",
    "REQ-SAG-0601",
    "REQ-SAG-0701",
    "REQ-SAG-0702",
    "REQ-SAG-0801",
    "REQ-SAG-0901"
  ],
  "sprint": "m-6",
  "stack": "phase-m",
  "target_boundary": "production decision/LLM/storage composition and thin surfaces",
  "vertical_rationale": "Real config, Db and LLM implementations meet only in the production composition root; one integration owns their shared writer and public surface cutover, after boundary contracts/tests have already closed.",
  "worktree": "../sc-agent-worktrees/sprint/m-6-remove-core"
}