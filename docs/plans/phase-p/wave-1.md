# Phase p, wave 1: restore `sc-decidr`

Code written for `sc-decidr` 0.4.1 runs unchanged on a new `sc-decidr` wheel, and the computer has one session database. The wave ends in the first prerelease.

- Base: develop 47750b5649d3adfd675e7b657cf90e1bff96fa40.
- Prototype: branch `scratch/phase-p-wave-1-cut`, one commit per sprint, in landing order. Its tree equals `scratch/phase-p-wave-1-restore` at 41c2c07a. The architect ran the full gate (`scripts/gate/rewrite.py`) there on 2026-12-25 and it passed on macOS arm64. Linux and Windows are not tested yet.
- Order: p1-core, then p1-wheel, because the wheel uses `session_database` and `session_reader`. p1-release and p1-decidr-cli run beside them. p1-prerelease is last.
- Between p1-core and p1-wheel, `sc-agent-py` does not build, because its old constant is gone. The size limit that `sc-decision-runner` then needs also lands with p1-wheel. p1-core therefore runs crate-level commands; p1-wheel runs the workspace gate.
- Budgets count added Rust production lines (no tests, constants, comments or blank lines) at about 115% of the prototype.

## p1-core

Prototype 84bbcc51. Modules `sc-agent-types`, `sc-agent-schema`, `sc-agent-http`, `sc-agent-config`, `sc-agent-root`, `sc-agent-sqlite`, `sc-decision-runner`, `sc-llm`. Prototype +53 -39 production lines; budget 61.

```rust
// sc-agent-types: was private
pub fn is_loopback_host(host: &str) -> bool;
// sc-agent-http: was private; now calls is_loopback_host
pub fn is_loopback(url: &str) -> bool;
// sc-agent-schema: replaces SESSION_DB_PATH
pub const SESSION_DB_FILE: &str = "sessions.sqlite3";
// sc-agent-schema: `provider` is new; LOOKUP_CACHED_SQL also compares responses.provider
pub struct CacheKey<'a> {
    pub request_sha256: &'a RequestDigest,
    pub model_requested: &'a str,
    pub provider: &'a str,
}
// sc-agent-config: SC_AGENT_HOME when nonempty, else .sc-agent in HOME (USERPROFILE on Windows)
pub fn global_folder(environment: &[(OsString, OsString)]) -> Result<PathBuf, Error>;
// sc-agent-root: `folder`, else the global folder of `environment`, joined with SESSION_DB_FILE
pub fn session_database(folder: Option<PathBuf>, environment: &[(OsString, OsString)]) -> Result<PathBuf, Error>;
pub fn session_reader(folder: Option<PathBuf>, environment: &[(OsString, OsString)]) -> Result<Arc<dyn SessionLogReader>, Error>;
// sc-agent-root: the `repository: &Repository` parameter is removed
pub fn runtime<P: ?Sized + 'static>(
    plan: RunPlan,
    cancel: &Arc<Cancel>,
    pick: fn(Api) -> Result<Box<P>, Error>,
    keyring: Arc<KeyringFn>,
) -> Result<RuntimeParts<P>, Error>;
```

| Path | Result |
| --- | --- |
| A run opens the database | `global_folder(plan.environment())/sessions.sqlite3`. `config_dir`, the log folder and the repository do not move it. |
| Neither home variable is set | `config.home`, also when `config_dir` is given |
| Provider with a key, `base_url` on localhost or a loopback IP | The key is sent to that address |
| Provider with a key, any other `base_url` | `config.key_endpoint`, http or https, before any key lookup |
| Provider without a key | Unchanged |
| An endpoint replied busy | Every later send of the process to that endpoint waits until its not-before time, also from another `Run` or a one-shot call, as in 0.4.1 |
| The same request and model were answered by another provider | A cache miss; the request is sent. The table, index and schema version do not change. |

`sc-agent-root` holds one private `static HOLDOFFS: LazyLock<Arc<Holdoffs>>`; every `runtime` call clones it. `sc-agent-types` does not change for this.

New error id in `sc-agent-types`: `sc_agent.run_ended`, category `validation`, action "Open a new Run for further calls."

Callers: `global_folder` by configuration loading and `session_database`; `session_database` by `runtime`, `session_reader` and the wheel's `database`; `session_reader` by the wheel's `reader`; `runtime` by `decision_run` only.

Breaking for Rust callers: `CacheKey` gains a field, `runtime` loses a parameter, and `SESSION_DB_PATH` is gone. No Rust consumer of these crates is known: judge-jev and plan-anchor use only the wheel and the `decidr` command, so there is no one to clear it with. p1-release lists the changes in `CHANGELOG.md` under "Breaking (Rust API)".

Removed: `SESSION_DB_PATH`, the second copy of the loopback test in `sc-agent-http`, and the inline home rule in `config_with_flags`.

Tests: `global_folder_prefers_sc_agent_home_then_the_user_home`; `runtime_uses_injected_keyring_without_environment_credentials` checks where the database file is and is not; the selection test covers three loopback addresses, one remote http and one remote https address; `runtimes_share_one_holdoff_map` checks that every run has the same map. The wait itself is covered in `sc-agent-types` with a virtual clock. No test may measure it in real time. `cache_lookup_returns_only_the_requested_providers_row` stores one request under two providers and looks up three; the runner tests check the provider passed to the lookup.

Records: ADR-SAG-0004, ADR-SAG-0020, ADR-SAG-0021, ADR-SAG-0023, REQ-SAG-0001, REQ-SAG-0003, REQ-SAG-0005, REQ-SAG-0011, REQ-SAG-0013, REQ-SAG-0019, REQ-SAG-0103, REQ-SAG-0135, REQ-SAG-0601, REQ-SAG-0621, REQ-SAG-0622, REQ-SAG-0812, REQ-SAG-0815.

## p1-wheel

Prototype ad3bfc1f. Module `sc-agent-py`, plus `sc-lint.toml`, so the sprint passes the workspace gate by itself. Prototype +155 -46 production lines; budget 178. The total of `sc-agent-py` is 969 (`scripts/gate/crate_size_report.py`). Limits, approved by Rand on 2026-12-25 (agt-phase-p.5): `sc-agent-py` 1005 and `sc-decision-runner` 460. The second is here because p1-core's provider match takes that crate to 411, and wave 2 needs the rest. A count over the limit goes to the architect; it is not a reason to change the design.

```python
# sc_agent
__all__ = ["Cancel", "decidr", "digest", "flush", "log", "logger", "send", "send_batch", "sitr"]

class Cancel:                        # final
    def __init__(self) -> None: ...
    def cancel(self) -> Envelope: ...

# Every keyword of Run, with these two defaults of their own.
def send(request, *, tool="decidr", cache=False, **run_options) -> Envelope: ...
def send_batch(requests, *, on_result=None, tool="decidr", cache=False, **run_options) -> Envelope: ...

# sc_agent.decidr
class Run:
    def __init__(self, *, ..., cancel: Cancel | None = None) -> None: ...
    def close(self) -> Envelope: ...
```

The shipped stubs spell out every keyword.

| Path | Result |
| --- | --- |
| `send`, `send_batch` | Open a `Run`, make one call, close it. No exception, except for extra positional arguments. |
| Unknown keyword, or a bad value for any argument | An error value, written to the general log as in 0.4.1. A bad `general_log` or `tool` still gives an error value. |
| The call succeeds, closing fails | The closing failure is the result. `on_result` has already delivered batch results, and the replies are stored. |
| The call fails and closing fails | The call's error, with the closing failure as a cause |
| `Run(...)` with an unknown, missing or wrongly typed keyword | `TypeError` |
| `Run(...)` with a refused value (empty tool, callback that is not callable) | The `Run` keeps the error; `send`, `send_batch`, `run_id` and `close` return it |
| `Run.send(None)`, or a batch containing an item that is not a request | One error value for the call; nothing is sent |
| `provider=` on `send` or `send_batch` | An error value, like any unknown keyword |
| `Run.close()`, called again | The first result |
| `Run.send` or `Run.send_batch` after `close()` or after leaving `with` | `sc_agent.run_ended`; nothing is sent and no row is written, so a run marked complete gains no rows (ADR-SAG-0023). A bad argument still returns its own error. The record sentence waits for Rand (agt-phase-p.27). |
| Leaving `with` | Same closing; a failure goes to Python's unraisable hook |
| `database(root)`, `reader(root)` | `root` is the folder that holds `sessions.sqlite3`; default `global_folder` |

The consumer template is 0.4.1's, sending through `sc_agent.send` and `sc_agent.send_batch`. The wheel's PyPI name and version lookups are `sc-decidr`.

Consumers: judge-jev and plan-anchor, through their committed client. Differences from 0.4.1 are listed in the release notes (p1-release).

`cache.md` in the wheel names the provider as part of the match and says that the module-level calls are uncached unless the caller passes `cache=True`.

Tests: 96 contract tests, among them `test_an_ended_run_refuses_to_send`, 9 loopback, 3 wheel import, template type check. Each contract test sets a temporary `SC_AGENT_HOME`. Replaced tests and what covers them:

| Removed | Covered by |
| --- | --- |
| `test_keyboard_interrupt_cancels_only_the_current_run` | `test_keyboard_interrupt_cancels_the_passed_cancel` |
| `test_logger_creation_error_uses_client_tool` | `test_logger_creation_error_is_returned_and_logged` |
| `test_lazy_submodules_and_public_inventory` | `test_root_calls_and_public_inventory`. The root import is eager again, as in 0.4.1. |
| `test_repeated_run_exit_reports_close_failure_to_unraisable_hook` | `test_close_is_idempotent_and_ends_the_run`, `test_a_failure_to_end_a_run_is_returned`, `ending_a_run_returns_the_first_log_failure_every_time` |

Not changed: the wait that wakes every 20 ms to notice Ctrl-C (`SIGNAL_POLL`). It is already on develop and meets REQ-SAG-0011: Python gives no wake for a pending signal during a native wait (agt-phase-p.12, declined).

Records: ADR-SAG-0001, ADR-SAG-0004, ADR-SAG-0005, ADR-SAG-0017, ADR-SAG-0019, ADR-SAG-0020, ADR-SAG-0021, ADR-SAG-0023, NFR-SAG-0003, REQ-SAG-0001, REQ-SAG-0002, REQ-SAG-0003, REQ-SAG-0004, REQ-SAG-0005, REQ-SAG-0007, REQ-SAG-0008, REQ-SAG-0011, REQ-SAG-0016, REQ-SAG-0017, REQ-SAG-0018, REQ-SAG-0019, REQ-SAG-0021, REQ-SAG-0103, REQ-SAG-0303, REQ-SAG-0601, REQ-SAG-0701, REQ-SAG-0702, REQ-SAG-0711, REQ-SAG-0817, REQ-SAG-0818.

## p1-release

Prototype 7a3836f0. Release metadata, `README.md`, `CHANGELOG.md`. No production lines; budget 0.

- `python_packages` and `python_distributions` carry `sc-decidr`, built from `crates/sc-agent-py` for Linux, macOS and Windows on x86-64 and ARM64. The placeholder package in `release/pypi/sc-decidr` is deleted.
- Edit `release/sc-publish-consumer-input.json`, run the pinned installer, and commit only its `release/publish-artifacts.toml`. The other 39 differing kit files are a separate issue.
- `CHANGELOG.md` lists every remaining difference from 0.4.1, lists the Rust API changes of p1-core under "Breaking (Rust API)", says how to fix a checkout whose `origin` is a local folder, and says that a test which opens a `Run` must set `SC_AGENT_HOME` to a temporary folder.

Checks: `release_artifacts.py validate-manifest` and `verify-version-lockstep`, `scripts/test_prerelease_tag.py`, `scripts/sc-publish-dry-run.sh checks`.

Records: ADR-SAG-0005, ADR-SAG-0017, ADR-SAG-0018, ADR-SAG-0019, ADR-SAG-0020, ADR-SAG-0023, NFR-SAG-0003, REQ-SAG-0815, REQ-SAG-0817.

## p1-decidr-cli

Prototype be6b2e03. Module `decidr`, test only; budget 0. `send_reaches_a_loopback_provider_at_the_systemone_path_and_decodes_the_answer` also checks `.value.model`, so all three fields that judge-jev's walking-decidr-trees skill reads (`.ok`, `.value.answers`, `.value.model`) are tested.

Records: REQ-SAG-0007, REQ-SAG-0501, REQ-SAG-0711.

## p1-prerelease

No code. Starts when the other four are closed and the wave's checks pass on Linux, macOS and Windows.

1. Both consumers' written clearances exist.
2. `/prerelease --publish` for 0.5.3 from the wave branch, on an explicit written request from the operator.
3. One version-pin PR in each consumer. Its own CI passes with no other change.
4. Rand makes one real judge-jev call on this prerelease (agt-phase-p.3). No agent makes it. The bead closes after it.

Records: ADR-SAG-0017, REQ-SAG-0817.
