# m-17: log (agt-m-17)

## description
Move the existing general-log helpers and repository discovery unchanged into sc-agent-log.

## Deliverables
1. Relocate log/report, repository, repository_identity and private hostname; change direct imports and remove their old definitions.

## design
Implementation source:69ebb1dd. Layer1 sc-agent-log is the lowest shared owner of general logging and repository discovery used by command, wheel and runner callers (ANC-021).

Move log (1080–1086), repository/hostname/repository_identity (1712–1772) and report (1817–1823) from legacy lib.rs. Keep their signatures and representations. log continues to submit the same event through sc-observability Logger.log; rotation and deletion remain solely sc-observability policy (ANC-024).

Move hostname_command_failure_is_a_typed_config_error with hostname. It supplies Err(std::io::Error::other("controlled hostname failure")) directly and checks config.repo plus the original failure text. The unchanged test starts no command, thread, timer or sleep (ANC-017). The new crate’s test module defines its own private `type Test = Result<(), Box<dyn std::error::Error + Send + Sync>>;`; it does not import legacy test-support wiring. Only the module path and local alias wiring change; the test body and assertions stay intact.

Use direct imports in the owned CLI, wheel, sitr and integration-test files. Run, the JSONL writer, default_logger and log_root remain legacy because their private configuration/lifecycle data is coupled. m-24 owns the later setup/SQL-sink behavior, coordinating config roots with m-22. after_failure/result stay in types. No facade or visibility widening.

Own crates/sc-agent-log/Cargo.toml for this crate’s dependencies. Log uses its approved initial lower edges, serde_json and sc-observability. Reuse existing manifest versions/features and locked resolutions. m-19 made the first registration of the six layer-1 crate manifests (third-party deps, publish metadata) at 9245ac11; from then on each crate's sprint owns its own Cargo.toml.

## acceptance_criteria
boundary:sc-agent-log — Direct imports compile, and the moved controlled hostname test retains its assertions. The downward boundary and no-Tokio rule hold. Run cargo build --locked --workspace --all-features; cargo test --locked --workspace --all-features; cargo fmt --check --all; cargo clippy --workspace --all-targets --all-features -- -D warnings; sc-lint lint sc-boundary --config sc-lint.toml. Preserve architecture/data-only guards. At sprint end, report per-crate size and extraction delta; overage does not block a sprint. No timing-based test, weakened assertion, golden regeneration, visibility widening or parallel implementation is introduced. Other identified legacy timing tests retain their explicit behavior owners.

## Metadata
{
  "adrs": [
    "ADR-SAG-0004",
    "ADR-SAG-0021"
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
    "crates/sc-agent-log/Cargo.toml"
  ],
  "phase": "m",
  "pr_target": "sprint/m-16-sqlite",
  "relation": "must_follow",
  "release_train": "",
  "requirements": [
    "REQ-SAG-0002",
    "REQ-SAG-0003",
    "REQ-SAG-0004",
    "REQ-SAG-0008",
    "REQ-SAG-0009"
  ],
  "sprint": "m-17",
  "stack": "phase-m",
  "target_boundary": "sc-agent-log",
  "worktree": "../sc-agent-worktrees/sprint/m-17-log"
}
