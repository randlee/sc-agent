m-17: log

Move the existing general-log helpers and repository discovery unchanged into the layer-3 core service sc-agent-log.

## Deliverables
1. Relocate log/report, repository, repository_identity and private hostname; retarget direct callers and delete their old definitions (REQ-SAG-0002, REQ-SAG-0005, ADR-SAG-0004, ADR-SAG-0019, ADR-SAG-0021).
2. Remove sc-agent-log Cargo dependencies on config, sqlite and schema, remove the corresponding boundary grants and reciprocal grants, and update only the resulting sc-agent-log Cargo.lock package entry. Set the owned log boundary comment/name to layer 3, core services (ADR-SAG-0004).

## Does Not Close
m-24 owns the repository() Git spawn-error/stderr preservation correction under REQ-SAG-0002; m-17 preserves that function's existing fallback behavior.

Implementation source:69ebb1dd. Layer-3 core service sc-agent-log is the lowest shared owner of general logging and repository discovery used by command, wheel and runner callers (ANC-021).

Move log (1080–1086), repository/hostname/repository_identity (1712–1772) and report (1817–1823) from legacy lib.rs. Keep their signatures and representations. log continues to submit the same event through sc-observability Logger.log; rotation and deletion remain solely sc-observability policy (ANC-024).

Move hostname_command_failure_is_a_typed_config_error with hostname. It supplies Err(std::io::Error::other("controlled hostname failure")) directly and checks config.repo plus the original failure text. The unchanged test starts no command, thread, timer or sleep (ANC-017). The new crate’s test module defines its own private `type Test = Result<(), Box<dyn std::error::Error + Send + Sync>>;`; it does not import legacy test-support wiring. Only the module path and local alias wiring change; the test body and assertions stay intact.

Use direct imports in the owned CLI, wheel, sitr and integration-test files. Run, the JSONL writer, default_logger and log_root remain legacy because their private configuration/lifecycle data is coupled. m-24 owns the later setup/SQL-sink behavior, coordinating config roots with m-22. after_failure/result stay in types. No facade or visibility widening.

Own crates/sc-agent-log/Cargo.toml for this crate’s dependencies. Log uses only sc-agent-types, serde_json and sc-observability. Reuse existing manifest versions/features and locked resolutions.

This extraction depends only on m-14. Remove unused Cargo edges from sc-agent-log to sc-agent-config, sc-agent-sqlite and sc-agent-schema; remove the corresponding allowed_dependencies / reciprocal allowed_dependents grants in the boundary manifests. The moved discovery and reporting functions need only the existing types Error helper and plain supplied values. log_root/default_logger stay legacy. m-24 uses the SessionLog port rather than reintroducing log -> SQLite/config. Schema grants are added only with actual typed-row imports.

Cargo.lock ownership is limited to the sc-agent-log package entry resulting from these dependency removals; preserve every unrelated package/resolution. The owned log boundary comment and name say layer 3, core services.

Shared-file landing uses the one append-only stack and its single writer. The completed registry/schema/types/config changes remain below m-17: m-19 -> m-13 -> m-14 -> m-15 in the existing stack. m-16 and m-17 take their actual completion order above that base; whichever appends second rebases its reciprocal SQLite/schema grant edits onto the first. Start and finish m-17 on the current pushed stack top, a descendant of its m-14 lower bound, preserving prior lib.rs deletions, caller imports, lock entries and boundary edits. These are landing/rebase rules, not an m-15/m-16 contract prerequisite or a new bead edge.

boundary:sc-agent-log — Direct imports compile, and the moved controlled hostname test retains its assertions. The downward boundary holds. Run cargo build --locked --workspace --all-features; cargo test --locked --workspace --all-features; cargo fmt --check --all; cargo clippy --workspace --all-targets --all-features -- -D warnings; sc-lint lint sc-boundary --config sc-lint.toml. Preserve architecture/data-only guards. At sprint end, report per-crate size and extraction delta; overage does not block a sprint. No timing-based test, weakened assertion, golden regeneration, visibility widening or parallel implementation is introduced. Read the Cargo manifests, the sc-agent-log lock entry and the four owned boundary manifests: the three unused outgoing edges and their reciprocal grants are absent, unrelated edges/resolutions are retained, and the log boundary comment/name says layer 3, core services. Use existing checks; add no gate.



Metadata:
{
  "adrs": [
    "ADR-SAG-0004",
    "ADR-SAG-0021",
    "ADR-SAG-0019"
  ],
  "branch": "sprint/m-17-log",
  "closure_type": "boundary",
  "difficulty": "hard",
  "layer": 8,
  "model_class": "",
  "owned_paths": [
    "crates/sc-agent-log/src/lib.rs",
    "crates/sc-agent/src/lib.rs",
    "crates/decidr/src/main.rs",
    "crates/sc-agent-py/src/lib.rs",
    "crates/sitr/src/main.rs",
    "crates/sc-agent/tests/config_and_values.rs",
    "crates/sc-agent/tests/records.rs",
    "crates/sc-agent/tests/sending.rs",
    "crates/sc-agent-log/Cargo.toml",
    "boundaries/sc-agent-log/sc-agent-log.toml",
    "boundaries/sc-agent-config/sc-agent-config.toml",
    "boundaries/sc-agent-sqlite/sc-agent-sqlite.toml",
    "boundaries/sc-agent-schema/sc-agent-schema.toml",
    "Cargo.lock"
  ],
  "phase": "m",
  "pr_target": "sprint/m-14-types",
  "relation": "must_follow",
  "release_train": "",
  "requirements": [
    "REQ-SAG-0002",
    "REQ-SAG-0003",
    "REQ-SAG-0004",
    "REQ-SAG-0008",
    "REQ-SAG-0005"
  ],
  "sprint": "m-17",
  "stack": "phase-m",
  "target_boundary": "sc-agent-log",
  "vertical_rationale": "Callers retarget imports in the same move; removing the log dependency edges requires reciprocal boundary-grant edits.",
  "worktree": "../sc-agent-worktrees/sprint/m-17-log"
}