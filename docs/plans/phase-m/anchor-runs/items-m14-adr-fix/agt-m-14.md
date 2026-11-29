# m-14: types (agt-m-14)

## description
M14-1 Move the existing Error/result helpers, slug and question digest, Decision/Llm traits and prompt constant unchanged (ADR-SAG-0001, REQ-SAG-0002, REQ-SAG-0009, REQ-SAG-0016, REQ-SAG-0017, REQ-SAG-0901).

## Deliverables
1. M14-1 Move the existing Error/result helpers, slug and question digest, Decision/Llm traits and prompt constant unchanged (ADR-SAG-0001, REQ-SAG-0002, REQ-SAG-0009, REQ-SAG-0016, REQ-SAG-0017, REQ-SAG-0901).

## design
Implementation source: 69ebb1dd. This is a behavior-preserving extraction from the monolithic crates/sc-agent/src/lib.rs, not a split into preparatory modules.

Layer-1 sc-agent-types is the lowest owner because existing callers share errors, slug validation, question digest and the wire contracts, with only sc-agent-schema below them.

Use direct imports in legacy lib.rs, named integration-test modules, decidr, the Python wheel, sitr and sc-treesitter. Keep Cancel and its private-state test together in legacy. The existing audit identifies cancel_signals_a_waiter_on_the_condition as timing-dependent. m-21 owns its controlled redesign and the later Cancel move. Keep schema() with its private callee answer_schema, plus contextual, after_cancel, Route, Holdoffs and every Route method, in legacy with their current callers; m-21 owns the later closed schema()/answer_schema move. No API visibility widening.

## This Sprint Does Not Close
m-21 owns retry, checked targets, reply metadata, digest redesign and existing legacy helpers that need changed APIs; m-25 splits the mixed transport body.

Exact baseline source partition:
- crates/sc-agent/src/lib.rs:74-144 — Error, after_failure and error
- crates/sc-agent/src/lib.rs:155-160 — result
- crates/sc-agent/src/lib.rs:426-440 — slug
- crates/sc-agent/src/lib.rs:1050-1066 — digest only; schema() (979-1049) stays in legacy
- crates/sc-agent/src/lib.rs:1140-1146 — Decision, Llm and DEFAULT_SYSTEM_PROMPT

Own crates/sc-agent-types/Cargo.toml for this crate’s dependencies. Types uses schema, serde/serde_json, thiserror and sc-sha. Reuse existing manifest versions/features and locked resolutions. m-19 made the first registration of the six layer-1 crate manifests (third-party deps, publish metadata) at 9245ac11; from then on each crate's sprint owns its own Cargo.toml.

## acceptance_criteria
boundary:sc-agent-types — Existing workspace tests and assertions pass after direct import changes. Validate the actual downward boundary and no Tokio in the moved layer-1 crate dependency graph. At sprint end, report per-crate size and net extraction delta; overage is addressed after the wave and never blocks a sprint.

Run cargo build --locked --workspace --all-features; cargo test --locked --workspace --all-features; cargo fmt --check --all; cargo clippy --workspace --all-targets --all-features -- -D warnings; sc-lint lint sc-boundary --config sc-lint.toml; and the retained architecture/data-only guards. Do not add timing-based tests, alter an assertion, regenerate goldens, widen public visibility or add a parallel implementation. Known timing-dependent legacy tests remain explicitly assigned to the behavior owners and are not certified by these moves.

## Metadata
{
  "adrs": [
    "ADR-SAG-0001",
    "ADR-SAG-0004",
    "ADR-SAG-0019"
  ],
  "branch": "sprint/m-14-types",
  "closure_type": "boundary",
  "difficulty": "hard",
  "layer": 4,
  "model_class": "",
  "owned_paths": [
    "crates/sc-agent-types/src/lib.rs",
    "crates/sc-agent/src/lib.rs",
    "crates/decidr/src/main.rs",
    "crates/sc-agent-py/src/lib.rs",
    "crates/sitr/src/main.rs",
    "crates/sc-treesitter/src/lib.rs",
    "crates/sc-agent/tests/config_and_values.rs",
    "crates/sc-agent/tests/holdoff.rs",
    "crates/sc-agent/tests/records.rs",
    "crates/sc-agent/tests/sending.rs",
    "crates/sc-agent/tests/support/mod.rs",
    "crates/sc-agent/tests/wires.rs",
    "crates/sc-agent-types/Cargo.toml"
  ],
  "phase": "m",
  "pr_target": "sprint/m-13-schema",
  "relation": "must_follow",
  "release_train": "",
  "requirements": [
    "REQ-SAG-0002",
    "REQ-SAG-0009",
    "REQ-SAG-0010",
    "REQ-SAG-0016",
    "REQ-SAG-0017",
    "REQ-SAG-0901"
  ],
  "sprint": "m-14",
  "stack": "phase-m",
  "target_boundary": "sc-agent-types",
  "worktree": "../sc-agent-worktrees/sprint/m-14-types"
}
