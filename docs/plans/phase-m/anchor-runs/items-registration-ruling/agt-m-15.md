# m-15: config (agt-m-15)

## description
M15-1 Move the existing independently movable configuration value/registry and credential code, keeping lookup and wire contracts unchanged (REQ-SAG-0009, REQ-SAG-0102, REQ-SAG-0103, REQ-SAG-0401).

## Deliverables
1. M15-1 Move the existing independently movable configuration value/registry and credential code, keeping lookup and wire contracts unchanged (REQ-SAG-0009, REQ-SAG-0102, REQ-SAG-0103, REQ-SAG-0401).

## design
Implementation source: 69ebb1dd. This is a behavior-preserving extraction from the monolithic crates/sc-agent/src/lib.rs, not a split into preparatory modules.

Layer-1 sc-agent-config is the lowest owner because the legacy runner, wire dispatch and wheel share the existing provider and credential data and callback-based key lookup without depending on transport.

Move Runner, ModelEntry with its private release parser, KeyringError with its From<String> implementation, key, Wire, Provider, the existing provider data and constants, workers, and RunArgs unchanged. key takes an injected callback and neither calls nor names keyring_wait or os_keyring; it uses dotenvy plus the existing types error helper. The two legacy keyring functions retain their bodies and take the moved KeyringError through a direct import. RunArgs and workers have no private dependencies outside the moved cluster.

Keep Setting, Options, Settings, Configuration, Models, Prompts, config, prefix, home_root, load, provider_named, candidates, SelectedModel, resolve, KeyringFn, model_catalog and doctor in the legacy crate. Their private coupling, discovery or call composition belongs to the later behavior work. Keep the whole keyring_timeout_test module at lib.rs:581–747 with keyring_wait and os_keyring. Retarget only its references to moved key and KeyringError. The source assertion production_timeout_is_fifteen_seconds still reads the legacy lib.rs unchanged. m-22 owns the mandatory controlled redesign of nonresponding_reader_is_a_typed_timeout, reader_failure_keeps_read_error, missing_key_names_environment_dotenv_and_keyring, and unavailable_platform_keyring_has_env_and_dotenv_fallbacks. This move does not relocate or certify those timing-dependent tests.

Replace broken imports in the declared CLI, wheel and existing test paths. Current model order, laya inputs, settings values and external signatures remain in use.

## This Sprint Does Not Close
m-22 owns typed settings and selection, credential binding and controlled keyring tests. m-25 owns the Route::post production split and consumes the future standalone sender from m-18.

Exact baseline source partition:
- crates/sc-agent/src/lib.rs:162-188 — Runner and ModelEntry with private release deserializer
- crates/sc-agent/src/lib.rs:461-523 — KeyringError and From<String> impl; key with injected keyring callback
- crates/sc-agent/src/lib.rs:749-874 — Wire, Provider, CLAUDE, GPT, TYPESAFE and PROVIDERS
- crates/sc-agent/src/lib.rs:1446-1451 — workers
- crates/sc-agent/src/lib.rs:1466-1476 — RunArgs

Own crates/sc-agent-config/Cargo.toml for this crate’s dependencies. Config uses types, serde/serde_json, sc-observability and dotenvy; OS keyring stays legacy for m-22. Reuse existing manifest versions/features and locked resolutions. m-19 made the first registration of the six layer-1 crate manifests (third-party deps, publish metadata) at 9245ac11; from then on each crate's sprint owns its own Cargo.toml.

## acceptance_criteria
boundary:sc-agent-config — Existing workspace tests and assertions pass after direct import changes. Validate the actual downward boundary and no Tokio in the moved layer-1 crate dependency graph. At sprint end, report per-crate size and net extraction delta; overage is addressed after the wave and never blocks a sprint.

Run cargo build --locked --workspace --all-features; cargo test --locked --workspace --all-features; cargo fmt --check --all; cargo clippy --workspace --all-targets --all-features -- -D warnings; sc-lint lint sc-boundary --config sc-lint.toml; and the retained architecture/data-only guards. Do not add timing-based tests, alter an assertion, regenerate goldens, widen public visibility or add a parallel implementation. Known timing-dependent legacy tests remain explicitly assigned to the behavior owners and are not certified by these moves.

## Metadata
{
  "adrs": [
    "ADR-SAG-0004",
    "ADR-SAG-0020"
  ],
  "branch": "sprint/m-15-config",
  "closure_type": "boundary",
  "difficulty": "hard",
  "layer": 5,
  "model_class": "",
  "owned_paths": [
    "crates/sc-agent-config/src/lib.rs",
    "crates/sc-agent/src/lib.rs",
    "crates/decidr/src/main.rs",
    "crates/decidr/tests/cli.rs",
    "crates/sc-agent-py/src/lib.rs",
    "crates/sc-agent/tests/config_and_values.rs",
    "crates/sc-agent/tests/sending.rs",
    "crates/sc-agent/tests/support/mod.rs",
    "crates/sc-agent/tests/wires.rs",
    "crates/sc-agent-config/Cargo.toml"
  ],
  "phase": "m",
  "pr_target": "sprint/m-14-types",
  "relation": "must_follow",
  "release_train": "",
  "requirements": [
    "REQ-SAG-0002",
    "REQ-SAG-0009",
    "REQ-SAG-0013",
    "REQ-SAG-0016",
    "REQ-SAG-0019",
    "REQ-SAG-0020",
    "REQ-SAG-0021",
    "REQ-SAG-0102",
    "REQ-SAG-0103",
    "REQ-SAG-0401",
    "REQ-SAG-0702",
    "REQ-SAG-0801"
  ],
  "sprint": "m-15",
  "stack": "phase-m",
  "target_boundary": "sc-agent-config",
  "worktree": "../sc-agent-worktrees/sprint/m-15-config"
}
