# Changelog

## Unreleased

- Use sc-config 0.5.2 from crates.io for configuration loading.

### Breaking

- `sitr query` now takes a built-in name, `--query` or `--query-file` followed
  by files or directories. It infers the grammar from each extension and
  returns per-match paths, line ranges, text and captures.
- `queries()` entries now include the language and description alongside the
  name and query text.

- The `models` configuration setting is now a list of rows instead of a map
  keyed by model name. Each row names a provider and model, requires its
  `released` date, and every provider row requires `base_url`. Rows from the
  global, local and environment layers are combined; a more specific layer
  replaces a row with the same short name and provider. Rewrite `models`
  tables in existing configuration files.
- The top-level `timeout_secs` setting (and `<TOOL>_TIMEOUT_SECS`) is removed;
  it was never applied. Set `timeout_secs` on a provider or model row, or pass
  a Run's `timeout_secs`. Configuration files that still set it are rejected.
- The seed `decider_4b` and `decider_2b` model rows are removed; configure a
  local decider provider and model rows instead.
- `sc-treesitter` public functions now return its own `Error` type instead of `sc_agent::Error`.

- `RunArgs`, `Runner`, `ModelEntry`, `KeyringError`, `key`, `workers`,
  `PROVIDERS`, `Provider`, `Wire`, and `TYPESAFE` moved from `sc_agent` to
  `sc_agent_config` without re-exports. Add a direct `sc-agent-config`
  dependency to use these items, including `RunArgs` with `Run::new`.
- Decision calls use one Rust/Python `Run` per command. Python exports native
  `Run` and `Logger` classes, `TYPESAFE`, `provider_keys()` and `models()`.
- Removed Python module-level `send`, `send_batch`, `Cancel`, the `provider=`
  argument, and CLI `--provider`. Set timeout/workers on the Run and select
  providers in model configuration. Invalid Python calls return
  `sc_agent.invalid_option`.
- The decision API now imports from `sc_agent.decidr`. Python error IDs change
  from `sc_agent_py.*` to `sc_agent.*` with the same suffix. Update callers
  that match the old strings.

## 0.4.1

- Add the `models` configuration setting mapping a model name to a built-in `provider` and wire `id`; a configured name wins over the built-in table, and the built-in `jev` now resolves to `jev-latest`.

## 0.4.0

- Fixed: restore the sc-decidr wheel's MIT license metadata, bundled license file and package summary.

- Replace the former seventeen-crate workspace with five crates: sc-agent, sc-decidr, sc-agent-py, sc-treesitter and sc-sitr.
- Ship one `sc-agent` wheel with decision and syntax-query APIs under `sc_agent.decidr` and `sc_agent.sitr`; sitr is no longer a separate wheel.
- Return tagged success or error values from the generated client instead of raising exceptions.
- Share one native sc-observability Logger between each consumer and its wheel calls.
- Preserve session records up to 1 MiB and support `--version` on both decidr and sitr.
- Adopt sc-runtime's merged sc-config engine, released on crates.io for source builds; wheels and binaries include it. Add `decidr.local.json` override layers and relocate global configuration with `SC_AGENT_HOME`. Environment values parse as JSON when possible, otherwise as strings. Publish sc-agent, sc-treesitter, sitr and decidr on crates.io; the PyO3 binding stays wheel-only.
- Breaking: remove the `log_root` configuration setting; session rows and the general log both use the fixed `~/.sc-agent` root, which `doctor` reports as a value.

### Consumer migration

- For an existing separate `sitr` wheel installation, follow the [sitr migration instructions](README.md#migrating-from-the-separate-sitr-wheel).
- For plan-anchor and judge-jev, render the shared `consumer.py.j2` template from the installed, pinned sc-agent wheel with the consumer's `client_name` and `sitr` settings. Handle returned errors instead of catching client exceptions.
- Obtain the logger handle from `sc_agent.decidr.logger`'s success value and pass that same handle as `general_log` to decision, batch and sitr calls; use the wheel's logging API for consumer events.
- Replace `CancelToken` with `sc_agent.decidr.Cancel` and call its `cancel()` method to stop work.
- `jev` is the Jev name the client accepts; the client sends the row's model id to TypeSafe (`jev-latest` since 0.4.1), never `jev` itself.

## 0.2.9

- 0.2.8 was not fully released: only `sc-agent-types` and `sc-agent-config` 0.2.8 reached crates.io; no GitHub Release or other channel was published. 0.2.9 is the first complete 0.2 release and contains everything listed under 0.2.8.
- Fix crates.io packaging of `sc-agent-secrets`, `sc-agent-http` and `sc-agent-log`: their dev-dependency on the crate itself is now declared by path, so `cargo publish` leaves it out of the published crate.

## 0.2.8

- Let consumers stop shared batch submission with an optional result predicate, draining submitted jobs before executor shutdown.
- Close test subprocess stdin explicitly and bound Rust CLI and repository-identity child processes with the shared child guard.
- Build release and dry-run wheels with the locked Cargo dependency set.

### Breaking (Rust API)

- `ErrorId` implementors must supply `base_category()`; structured errors expose category, status, attempts, and retry-after details where available.
- Error details are boxed in `DecisionError::Backend.detail`, `DecisionError::SchemaMismatch.detail`, `LogError::InvalidName.cause`, `LogError::RowsLost.last`, `SecretsError::DotenvRead.source`, `SecretsError::KeyringRead.source`, and `ParseCause::Redacted`. Optional fields retain their `Option` wrapper. `HttpError::Network.cause` was already boxed.
- ADR-SAG-0019 enlarged `ErrorDetail`; boxing avoids Clippy's `result_large_err` and follows the existing `Box<ProviderReply>` pattern. Owner ruling: `agt-phase-b.4`. JSON output and the Python wheel are unchanged.

### Consumer migration

- Python 3.11 or newer is required. Install `sc-agent` at the same version when using the optional tree-sitter section of the generated consumer.
- `send_batch` returns results in input order; `on_result` receives them as they finish. Use the structured error category and `retryable` fields instead of interpreting error messages.

## 0.2.7 (prerelease)

- Preserve typed answers, native send counts and error wire details in shared batch results.
- Validate fixture answers against their questions and redact serialized batch records.
- Recheck remote-judging consent in the selected repository for each call.

## 0.2.6 (prerelease)

- Share Jev batch settings, validation, fixture handling, streaming and result records in the generated consumer.
- Parse and validate typed NOUL, choice, score and box answers through the wheel.
- Isolate consumer settings test modules and make the sitr closed-stdout test deterministic.

## 0.2.5 (prerelease)

- Report missing optional sitr dependencies from generated consumer extraction.
- Identify the source wheel template in generated clients and retain generic shared error defaults.
- Publish integration run pages and a report index.

## 0.2.4 (prerelease)

- Generated consumers use one raisable ClientError for wheel and local errors, with the common error envelope and unchanged Rust messages and recovery text.
- Remove the redundant generated call/call_batch transport APIs; use call_result/call_batch_results.
- Complete Rust recovery guidance and log each failed runner result once with native id, category, provider, status, message and action. Missing-provider errors name credential variables; authentication messages withhold response bodies.

## 0.2.3 (prerelease)

- Preserve quota classification for context-overflow-shaped responses with a quota HTTP status.
- Let generated consumers map `decision.context_exceeded` through the optional `context_exceeded` key, falling back to its stored category code.

## 0.2.2 (prerelease)
