m-20: sc-agent-schema behavior

Own full typed Jev request/answer/model-list and persistence SQL contracts.

## Deliverables
1. Implement the owned behavior and its real deterministic tests.
2. Preserve the future integration criteria and remove the replaced implementation.

Future scope requiring its own plan review; no dispatch or implementation completion is claimed.

Layer-1 sc-agent-schema is the data-only owner shared by shapes, runtime and storage. Complete the existing Jev request/answer/model-list declarations against REQ-SAG-0201 without changing the request semantics. Keep raw wire JSON at adapter edges, with typed Rust rows read back.

ADR-SAG-0023 fixes the storage contract: messages, responses, runs, run_entries, run_ends and schema_versions only, the cache index on request_sha256/model_requested/insert_seq DESC, WAL, the initial current version and bounded cancellable lock policy. Put all literal DDL, indexes and parameterized core statements in src/constants.rs, with no SQLite dependency or upgrade code. Tool-owned tables are defined by their tools and join on run_id; the wheel defines none.

MessageRow carries request_sha256 and canonical request_json. NewResponseRow carries session_id, request_sha256, model_requested, repo/project/agent_role/tool/tool_version, result_json, provider, optional model_answered and optional usage_json. RunRow carries run_id, tool and mode. RunEntryRow carries run_id, entry_seq, request_sha256, session_id and cached. SchemaVersionRow carries owner and schema_version. Derive their stored/read representations and preserve all ADR column nullability and keys. Do not add response_questions, kind, attempts, parent_session_id or run_starts. RunEndRow holds only run_id; its run_ends row is insert-only, primary/foreign key to runs.

Define the typed reply data consumed by the shared contracts: value, optional model_answered and optional usage. Selected provider identity is carried once from selection. Null means the reply reported no corresponding metadata; do not substitute the requested model as the answered model. Keep m1-15/L2-27 FIX. No digest redesign or SQL execution is assigned here.

Preserve the preexisting full typed LlmRequest/LlmMessage/LlmReply and DecisionReply data contracts, with distinct SessionId, RunId and request/question digest identities. Resolve one effective system prompt before canonical hashing: explicit LLM system overrides system-role fallback; decision calls use the configured per-model override or built-in prompt. Adapters receive that effective prompt once. Persist the complete canonical conversation and new user message on resume, not only the last exchange.

Define ResponseRow as generated insert_seq plus NewResponseRow, with the response fields declared once; new writes do not invent an insert_seq. Define SuccessfulQuery borrowing MessageRow, NewResponseRow and RunEntryRow, and CacheKey borrowing RequestDigest and model_requested. These parameter groups are the data-only inputs of m-21 SessionLog. Preserve existing columns, keys, nullability and path; add only the approved run_ends row and reverse-lookup index.

Add the shipped INSERT/read statements for run_ends and run_entries_session_idx(session_id, request_sha256), retaining the cache index and run-entry primary key. No tool/mode/model/provider/repo/project/role filter index is added. Further indexes need a named query. ULID creation time is the accepted time source; no timestamp column or status field is added.

Define the data-only ReadQuery (SQL text, bound scalar parameters and expected SchemaVersionRow values) and ReadRows used by SessionLogReader. Expected versions include core and each joined tool owner. Keep typed decoding of fixed session-by-id and run-by-id projections on existing row types, including optional RunEndRow and empty runs; no engine, permission policy or upgrade code lives here. Shipped core statements have this one owner; callers may supply version-pinned read-only SQL as data. Tool packages own their DDL and ordered forward steps; the SQLite adapter executes them. Core SQL version stays current-only, with no core upgrade chain before 1.0.

boundary:sc-agent-schema — Typed request/answer and storage-row round trips retain the required numeric/identity/optional metadata fields. The six-table literal SQL and exact cache predicate match approved ADR-SAG-0023. SQLite execution tests live with m-16/m-24; no database dependency or upgrade code appears in schema. This behavior bead still has its own plan review before dispatch. Round-trip each documented example for all four Jev question types, model list and metadata without loss or rounding, using fixed in-memory row fixtures for representation checks. Verify canonical effective-prompt and full resumed-conversation identity; real SQLite predicates are proved through m-16 at m-24 composition. Verify run_ends has only run_id, reverse entries-for-session uses the one new composite index, and fixed read projections preserve empty runs and the existing identity fields. No tool schema or upgrade implementation enters schema.

Future behavior plan, not in the move-only dispatch index. No group poured or QA pass claimed.

Metadata:
{
  "adrs": [
    "ADR-SAG-0004",
    "ADR-SAG-0023"
  ],
  "branch": "sprint/m-20-schema-behavior",
  "closure_type": "boundary",
  "difficulty": "hard",
  "layer": 20,
  "model_class": "",
  "owned_paths": [
    "crates/sc-agent-schema/",
    "crates/sc-agent/src/lib.rs",
    "crates/sc-agent/tests/config_and_values.rs",
    "crates/sc-agent/tests/wires.rs"
  ],
  "phase": "m",
  "pr_target": "sprint/m-13-schema",
  "relation": "must_follow",
  "release_train": "",
  "requirements": [
    "REQ-SAG-0004",
    "REQ-SAG-0007",
    "REQ-SAG-0009",
    "REQ-SAG-0201"
  ],
  "sprint": "m-20",
  "stack": "phase-m",
  "target_boundary": "sc-agent-schema",
  "worktree": "../sc-agent-worktrees/sprint/m-20-schema-behavior"
}