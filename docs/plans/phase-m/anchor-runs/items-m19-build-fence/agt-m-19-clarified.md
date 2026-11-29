# m-19: registry (agt-m-19)

## description
Register the build and release dependencies for the layer-1 extractions and standalone SQLite/HTTP implementations.

## Deliverables
1. Register manifests, lockfile and approved boundary edges.
2. Make the real published dependency closure publishable and render release outputs through the pinned kit. Runtime source is unchanged.

## design
Use implementation baseline69ebb1dd. This is one workspace registry transaction, not a module split or Rust source move.

Manifest targets: sc-agent-schema/types/config/sqlite/log/http are layer1; decidr and sc-agent-py are layer4. The build-only macOS Python-symbol linkage in crates/sc-agent-py/build.rs stays in sc-agent-py (layer 4), its only consumer; no lower crate uses it. sitr/sc-treesitter remain the separate stack in ADR-SAG-0004; legacy sc-agent is a temporary migration package. Shared implementation lands in layer1, the lowest layer used by shape, runner and surface callers. Workspace, lock, boundary and release files contain build metadata, not a new application layer (ANC-021).

Keep m-0’s initial permitted boundary edges. Pre-register the next wave-one imports in Cargo manifests and the lockfile: legacy sc-agent ->schema/types/config/log, decidr and wheel ->types/config/log, sitr ->types/log, sc-treesitter ->types. These imports become active in the later source moves; registering them once here keeps shared manifests and Cargo.lock out of sibling Rust fences. Other callers add their permitted lower dependencies at first use.

Schema has only serde/serde_json dependencies and no SQLite dependency or upgrade code (ANC-025). Types uses schema, serde/serde_json, thiserror and sc-sha. Config uses types, serde/serde_json, sc-observability and dotenvy; OS keyring stays legacy for m-22. Log uses its approved initial lower edges, serde_json and sc-observability. Reuse existing manifest versions/features and their locked resolutions.

Register m-16's rusqlite =0.43.0 with bundled, serde_json and initial schema/types edges, and m-18's existing ureq/json, serde_json and types edge. Before the registry guard runs, its execution stack must contain the approved per-crate-reporting and rusqlite-allowance changes carried from plan/phase-m; preserve m-0’s package inventory, existing-trait exemptions and data-only guards. This registry step edits no gate code. m-16 and m-18 implement unused standalone crates after m-14, parallel with m-15. m-17 follows m-15 and consumes no new SQLite API.

Use release/sc-publish-consumer-input.json and the kit pin to register publishable path dependencies in dependency order, including sqlite pulled into the log closure by the initial edge. Render only the corresponding kit-owned release outputs; no kit edits or pin advance. Registry requirements remain ["NONE"] under the authorized no-runtime-change exception; ADR-SAG-0004/0017/0018 govern build/release ownership. No split module, facade, re-export or public visibility widening.

## acceptance_criteria
boundary:workspace registry — Cargo.lock resolves under --locked, the approved boundaries pass, and the pinned-kit input contains the real published closure in dependency order. Existing workspace behavior/tests remain intact. Run cargo build --locked --workspace --all-features, cargo test --locked --workspace --all-features, cargo fmt --check --all, cargo clippy --workspace --all-targets --all-features -- -D warnings, and sc-lint lint sc-boundary --config sc-lint.toml. Preserve architecture/data-only guards. At sprint end, report per-crate size; an overage is addressed after the wave and cannot block a sprint.

## Metadata
{
  "adrs": [
    "ADR-SAG-0004",
    "ADR-SAG-0017",
    "ADR-SAG-0018"
  ],
  "branch": "sprint/m-19-registry",
  "closure_type": "boundary",
  "difficulty": "normal",
  "layer": 2,
  "model_class": "",
  "must_follow": [
    "agt-m-0"
  ],
  "owned_paths": [
    "Cargo.toml",
    "Cargo.lock",
    "boundaries/",
    "crates/sc-agent/Cargo.toml",
    "crates/decidr/Cargo.toml",
    "crates/sc-agent-py/Cargo.toml",
    "crates/sitr/Cargo.toml",
    "crates/sc-treesitter/Cargo.toml",
    "crates/sc-agent-schema/Cargo.toml",
    "crates/sc-agent-types/Cargo.toml",
    "crates/sc-agent-config/Cargo.toml",
    "crates/sc-agent-log/Cargo.toml",
    "release/sc-publish-consumer-input.json",
    "release/",
    ".github/workflows/",
    "crates/sc-agent-sqlite/Cargo.toml",
    "crates/sc-agent-http/Cargo.toml",
    "crates/sc-agent-py/build.rs"
  ],
  "phase": "m",
  "pr_target": "sprint/m-0-skeleton",
  "relation": "must_follow",
  "release_train": "",
  "requirements": [
    "NONE"
  ],
  "sprint": "m-19",
  "stack": "phase-m",
  "target_boundary": "sc-agent",
  "vertical_rationale": "One prerequisite consumes m-0\u2019s eleven skeleton crates and boundary inventory and owns the shared workspace manifests, Cargo.lock, boundary registry and pinned publish closure as one transaction; this pre-registration keeps those cross-crate files out of subsequent disjoint Rust fences. No runtime code is extracted.",
  "worktree": "../sc-agent-worktrees/sprint/m-19-registry"
}
