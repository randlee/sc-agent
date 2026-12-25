# m-13: schema (agt-m-13)

## description
M13-1 Move the already defined Jev answer/LLM value types unchanged (REQ-SAG-0201, REQ-SAG-0007, REQ-SAG-0009).

## Deliverables
1. M13-1 Move the already defined Jev answer/LLM value types unchanged (REQ-SAG-0201, REQ-SAG-0007, REQ-SAG-0009).

## design
Implementation source: 69ebb1dd. This is a behavior-preserving extraction from the monolithic crates/sc-agent/src/lib.rs, not a split into preparatory modules.

Layer-1 sc-agent-schema is the lowest owner because the baseline answer types and JSON request values are shared by shape validation, adapters and their tests and require no other internal crate.

Delete the moved definitions from legacy lib.rs and use direct sc-agent-schema imports there for schema(), the Decision/Llm traits and the wire implementations. Retarget Answer in config_and_values.rs and LlmRequest in wires.rs. Spell Answer::Score.legend with the existing Prompts alias’s exact underlying BTreeMap<String, String> type in schema; keep the private legacy alias for ask/config without exposing another public API. Keep existing serde attributes, Value aliases and message fields. No new schema or DDL.

## This Sprint Does Not Close
m-20 owns full Jev types and core SQL. m-14 moves the existing question digest and traits after this extraction; schema() and answer_schema stay together in legacy for m-21’s closed-boundary move and contract changes.

Exact baseline source partition:
- crates/sc-agent/src/lib.rs:950-978 — Bounds and Answer
- crates/sc-agent/src/lib.rs:1132-1139 — DecisionRequest, DecisionResult, LlmRequest

Own crates/sc-agent-schema/Cargo.toml for this crate’s dependencies. Schema uses only serde/serde_json, with no SQLite dependency or upgrade code (ANC-025). Reuse existing manifest versions/features and locked resolutions. m-19 made the first registration of the six layer-1 crate manifests (third-party deps, publish metadata) at 9245ac11; from then on each crate's sprint owns its own Cargo.toml.

## acceptance_criteria
boundary:sc-agent-schema — Existing workspace tests and assertions pass after direct import changes. Validate the actual downward boundary and no Tokio in the moved layer-1 crate dependency graph. At sprint end, report per-crate size and net extraction delta; overage is addressed after the wave and never blocks a sprint.

Run cargo build --locked --workspace --all-features; cargo test --locked --workspace --all-features; cargo fmt --check --all; cargo clippy --workspace --all-targets --all-features -- -D warnings; sc-lint lint sc-boundary --config sc-lint.toml; and the retained architecture/data-only guards. Do not add timing-based tests, alter an assertion, regenerate goldens, widen public visibility or add a parallel implementation. Known timing-dependent legacy tests remain explicitly assigned to the behavior owners and are not certified by these moves.

## Metadata
{
  "adrs": [
    "ADR-SAG-0004",
    "ADR-SAG-0023"
  ],
  "branch": "sprint/m-13-schema",
  "closure_type": "boundary",
  "difficulty": "hard",
  "layer": 3,
  "model_class": "",
  "owned_paths": [
    "crates/sc-agent-schema/src/lib.rs",
    "crates/sc-agent/src/lib.rs",
    "crates/sc-agent/tests/config_and_values.rs",
    "crates/sc-agent/tests/wires.rs",
    "crates/sc-agent-schema/Cargo.toml"
  ],
  "phase": "m",
  "pr_target": "sprint/m-0-skeleton",
  "relation": "must_follow",
  "release_train": "",
  "requirements": [
    "REQ-SAG-0007",
    "REQ-SAG-0009",
    "REQ-SAG-0201"
  ],
  "sprint": "m-13",
  "stack": "phase-m",
  "target_boundary": "sc-agent-schema",
  "worktree": "../sc-agent-worktrees/sprint/m-13-schema"
}
