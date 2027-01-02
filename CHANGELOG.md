# Changelog

## Unreleased

- Add the optional consumer template variable `script_runner` (default `python3`).

## 0.6.5

- Add built-in sitr queries for C# classes, interfaces and records, and C function declarations.

## 0.6.4

- Add `sc_agent.judging` for shared verdict rules and the `result_runs`, `results` and `result_sessions` tables, including migration from existing consumer tables.
- Add consumer template helpers `redact_sensitive`, `strict_loads` and `bound_depth`.

## 0.6.3

- Restore the 15-second limit on an unanswered OS keychain prompt; the call returns `secrets.keyring_timeout` with guidance to approve access or set the key.

## 0.6.2

### Breaking (Rust API)

- `sc_agent_log::repository` now accepts `Option<&Path>`; pass `None` to use the working directory.

## 0.6.0

- The macOS `decidr` and `sitr` programs no longer require Python to be installed.
- Use sc-config 0.5.2 from crates.io for configuration loading.
- The Python wheel publishes on PyPI as `sc-decidr` again, imported as
  `sc_agent`; the empty `sc-decidr` forwarding release is dropped. It keeps
  0.4.1's root calls (`send`, `send_batch`, `Cancel`, `logger`, `log`, `flush`
  and `digest`) and the consumer template; the differences are listed under
  Breaking.
- `send` and `send_batch` accept every `Run` option as well as their 0.4.1
  keywords other than `provider`. `tool` defaults to `decidr` and `cache` to
  `False`. `Run` also accepts `cancel=`.
- `Run.close()` ends a run and returns a close or logger-shutdown failure as a
  value. `send` and `send_batch` return that failure as their result.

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
- The `laya` configuration block (`laya.host`, `laya.port`, `laya.model`) is
  rejected with `config.invalid`. The built-in `laya` provider is at
  `http://localhost:11435/v1`. For another address or model, add a `providers`
  row under a new name (`base_url`, `"wire": "systemone"`, `timeout_secs`; the
  built-in name `laya` cannot be redefined) and a `models` row that names it.
- The top-level `timeout_secs` setting (and `<TOOL>_TIMEOUT_SECS`) is removed;
  it was never applied. Set `timeout_secs` on a provider or model row, or pass
  a Run's `timeout_secs`. Configuration files that still set it are rejected.
- The seed `decider_4b` and `decider_2b` model rows are removed; configure a
  local decider provider and model rows instead.
- Decision calls use one Rust/Python `Run` per command. Python exports native
  `Run` and `Logger` classes, `TYPESAFE` and `provider_keys()`.
- Removed the Python `provider=` argument and CLI `--provider`; select
  providers in model configuration. `send` and `send_batch` return `provider=`,
  like any unknown keyword, as `sc_agent.invalid_option`; `Run(provider=)`
  raises `TypeError`.
- There is one session database per computer,
  `<global folder>/sessions.sqlite3`, where the global folder is
  `SC_AGENT_HOME` when set, else `~/.sc-agent`. An explicit
  `config_dir`/`--config-dir` does not move it, and the `root` argument of
  `database()` and `reader()` names the folder that holds it. Existing
  databases are not read, moved or deleted. Because repositories now share the
  database, a cached reply can come from another repository or project, though
  never from another provider: the reply cache, which 0.4.1 did not have,
  matches the request hash, the requested model and the provider name, not the
  server address. A test that opens a `Run` must set `SC_AGENT_HOME` to a
  temporary folder: a local test server standing in for a provider is recorded
  under that provider's name, so its replies could be reused for real calls. The
  `sessions.jsonl` files 0.4.1 wrote under `~/.sc-agent/sessions/` are not
  imported.
- `Run` and the other new decision APIs import from `sc_agent.decidr`; the
  0.4.1 root calls stay at `sc_agent`. Python error IDs start with `sc_agent.`
  instead of `sc_agent_py.`. `sc_agent_py.invalid_call` has no successor of the
  same name: see the `TypeError` entry. Update callers that match the old
  strings.
- Some bad arguments now raise `TypeError`, where 0.4.1 returned every one as a
  value: a missing or extra argument, or a wrong type, for `logger`, `log`
  (`event` not a dict), `flush` (including `None`) or `digest` (`request` not a
  dict, `question` not a string); any argument to `Cancel()` or `cancel()`; and
  extra positional arguments to `send` or `send_batch`. `Run(...)` raises it for
  an unknown, missing or wrongly typed keyword. Everything else returns an error
  value, including bad keyword values and requests passed to `send` and
  `send_batch`, a logger of the wrong type passed to `log` or `digest`, and a
  `sleep`, `keyring_lookup` or `on_result` that is not callable.
- `log()` returns `log.write` for an event that sets `service`, `identity`,
  `version` or `timestamp`; 0.4.1 let the event override them.
- `Cancel` cannot be subclassed.
- A checkout whose `origin` is a local path or a `file://` URL has no repository
  identity: `send`, `send_batch`, every `Run` call and `decidr send` return
  `config.repo`, and there is no substitute identity. `logger`, `log`, `flush`,
  `digest` and the sitr calls are not affected. A `git worktree` shares its
  repository's `origin`, so it behaves like the main checkout. Set `origin` to
  the real URL, or remove it (the identity is then `local/<host>/<folder>`).
- A provider with a key accepts a `base_url` override only when its host is
  loopback; any other host returns `config.key_endpoint`.

#### Breaking (Rust API)

- `sc-agent-schema::SESSION_DB_PATH` is removed and replaced by
  `SESSION_DB_FILE`.
- `sc-agent-schema::CacheKey` gains a `provider` field.
- `sc-agent-root::runtime` no longer accepts a repository argument.
- `sc-treesitter` public functions now return its own `Error` type instead of `sc_agent::Error`.
- `RunArgs`, `Runner`, `ModelEntry`, `KeyringError`, `key`, `workers`,
  `PROVIDERS`, `Provider`, `Wire`, and `TYPESAFE` moved from `sc_agent` to
  `sc_agent_config` without re-exports. Add a direct `sc-agent-config`
  dependency to use these items, including `RunArgs` with `Run::new`.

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
