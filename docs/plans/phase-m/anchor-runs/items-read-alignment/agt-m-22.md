m-22: sc-agent-config behavior

Own typed configuration resolution, configurable provider/model rows and credential policy inputs.

## Deliverables
1. Resolve typed settings and complete provider/model rows, retaining current configuration inputs and credential precedence.
2. Resolve a destination-bound selection and generic model prompt once for shared callers.
3. Redesign the inherited keyring wait/worker coverage with controlled inputs; rewrite all four timing-dependent tests.

This is a future behavior plan requiring its own plan review. It does not authorize dispatch or claim public caller/storage integration.

Preserve nine-layer sources, file/setting reports, explicit extra settings and baseline key lookup. Keep laya.host/laya.port and DECIDR_LAYA__PORT as inputs to laya provider rows; retain family default and typed missing-port behavior for decider. Define provider and complete model row keys, override namespace and merge/validation once; seeded providers accept configurable records and the typed credential binding remains tied to its configured provider/origin. Seeded rows have validated published dates; configured complete rows can omit dates because their short-name override wins. Newest seeded row otherwise wins, equal release dates follow existing row order and keyless/first available key rules as restored by the merged wave-4d record correction. Allow generic decidr.<model>-system-prompt over all model rows. Preserve options including tool/version/cache/run inputs, catalog independent of session identity, keyring seam and structured Options/Selected. Model/provider override order is explicit Run timeout > model > provider; remove global timeout, and apply validated provider/model retry overrides to the types-owned defaults with errors naming the setting. Group related arguments in existing structs; no new helper tuple. Keep doctor’s current behavior and expose data/source accessors without secrets. Assign stable typed config errors with id, category and action in the detailed wave plan. Do not edit Route::post; m-25 wires separate preflight.

The layer-3 sc-agent-config boundary owns configuration and credential lookup because both layer-5 callers consume the same resolved values. It depends on the actual m-15 data extraction and m-21 shared typed target/error contracts. The coupled keyring_wait/os_keyring worker and timing-dependent tests remain in legacy during the move-only extraction; m-26 owns their deterministic redesign in legacy. This bead keeps configuration/keyring worker behavior and later moves, preserving those controlled tests, timeout-vs-read-error classification and fallback assertions. No new Clock trait. Existing test names (module keyring_timeout_test at baseline69ebb1dd): nonresponding_reader_is_a_typed_timeout, reader_failure_keeps_read_error, missing_key_names_environment_dotenv_and_keyring, unavailable_platform_keyring_has_env_and_dotenv_fallbacks.

This tier-3 config service returns resolved values to tier-6 roots; it does not import the log, SQLite or HTTP peer. Roots combine repository/general-log discovery with config values and inject the two session ports. The config boundary label is tier3. Storage reader and tool upgrades stay with m-24/m-6; no schema SQL or migration is added here.

Retain controlled config and lookup tests: exact precedence, unknown keys, environment parsing, missing project, extra settings, base_url credential refusal, same-date tie behavior, source reporting, Laya inputs and generic model prompt overrides.

The four named keyring tests above are rewritten deterministically. Controlled cases supply reader success/missing/read-failure, deadline expiry and cancellation explicitly; no sleep, real scheduling race or recv_timeout decides results. Verify returned error identity/action/message and environment/.env fallback assertions, not merely completion. Run cargo test --locked -p sc-agent-config --all-features, affected legacy tests, cargo fmt --check --all, cargo clippy -p sc-agent-config --all-targets --all-features -- -D warnings, and the existing boundary analyzer. Current-shape changes and call-site fences remain subject to this behavior wave’s separate plan review.

Future config behavior bead, reserved after the move-only wave; own plan review required before adding it to the dispatch index or pouring a dev group. Registered now to own the mandatory deterministic redesign ordered by ai-lead message01M8J80V5XMDW2DNAEJQAWFP4M. Not final or dispatched.

Metadata:
{
  "adrs": [
    "ADR-SAG-0004",
    "ADR-SAG-0020"
  ],
  "branch": "sprint/m-22-config-behavior",
  "closure_type": "boundary",
  "difficulty": "hard",
  "layer": 8,
  "model_class": "astra",
  "owned_paths": [
    "crates/sc-agent-config/",
    "crates/sc-agent/src/lib.rs",
    "crates/sc-agent/tests/config_and_values.rs",
    "crates/sc-agent/tests/sending.rs",
    "crates/sc-agent/tests/wires.rs",
    "crates/sc-agent/tests/support/mod.rs",
    "crates/decidr/src/main.rs",
    "crates/sc-agent-py/src/lib.rs",
    "boundaries/sc-agent-config/sc-agent-config.toml"
  ],
  "phase": "m",
  "pr_target": "sprint/m-21-types-behavior",
  "relation": "must_follow",
  "release_train": "",
  "requirements": [
    "REQ-SAG-0002",
    "REQ-SAG-0010",
    "REQ-SAG-0013",
    "REQ-SAG-0019",
    "REQ-SAG-0020",
    "REQ-SAG-0021",
    "REQ-SAG-0102",
    "REQ-SAG-0103",
    "REQ-SAG-0401",
    "REQ-SAG-0701",
    "REQ-SAG-0801"
  ],
  "sprint": "m-22",
  "stack": "phase-m",
  "target_boundary": "sc-agent-config typed configuration and credential resolution",
  "worktree": "../sc-agent-worktrees/sprint/m-22-config-behavior"
}