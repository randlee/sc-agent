# agt-m-1-sc-agent-config: sc-agent-config layer-1 work

Implement typed config, provider/model overlays, credential preflight and policy/default data inside sc-agent-config using m-1's frozen contracts.

## Deliverables
1. M2-1 Replace the compiled registry resolution with typed configurable rows for all approved aliases/families; preserve sc-config precedence and configured additions.
2. M2-2 Implement shared option/timeout/prompt resolution and destination-bound key preflight, once per call.
3. M2-3 Supply configurable retry/default data to the shared algorithm; keep deterministic keyring/fallback tests.

## This Sprint Does Not Close
Assembled CLI/wheel provider selection, prompt requests and both callers' policy wiring close in m-6; this sprint proves only the config boundary.

## Design

### Config contract (implemented with baseline behavior here, extensible resolution in m-2)
```rust
pub enum Wire { Jev, Chat, Messages } // existing format enum, moved from the baseline
pub struct RetrySettings { pub max_sends: Option<u32>, pub backoff: Option<BackoffSettings>, pub rules: Option<ResponseRules> }
pub struct ProviderEntry { pub name: String, pub base_url: String, pub wire: Wire,
    pub credential: Option<CredentialBinding>, pub timeout_secs: f64, pub retry: RetrySettings }
pub struct ModelEntry { pub provider: String, pub id: String, pub released: Option<String>,
    pub timeout_secs: Option<f64>, pub retry: Option<RetrySettings> }
pub struct CredentialBinding { /* source and the origin it was configured for; never Debug */ }
pub struct Selected { pub wire: Wire, pub target: CallTarget, pub model: String, pub timeout: Duration, pub policy: RetryPolicy }
pub fn select(options: &Options, keyring: &KeyringFn) -> Result<Selected,Error>;
```
RunArgs moves from the existing Run block to config, preserving its consumed fields; settings-only resolution owns CLI-over-config option/worker precedence. Existing Setting/Settings/Configuration interfaces move with their tests. Config imports types, never log.

The moved baseline selector keeps jev resolving to the newest Jev model in the table unless a configuration file sets another default. m-2 adds configurable-row resolution without changing that default rule.

Settings replaces repeated config arguments; Selected replaces repeated target/model/timeout/policy arguments in prepare/send signatures. Seed registry/default data in constants.rs. Config overlays follow sc-config's existing precedence, provider rows keyed by name and models by alias; only supplied fields replace prior fields. Config may add/override any seed, including jev/haiku/luna provider reassignment. Aliases: jev, haiku, luna, laya, decider, sonnet, opus, fable, terra, sol, astra. jev selects newest Jev unless overridden. Laya/decider are families, never concrete hard-coded local model IDs; configured rows provide local model IDs and nondefault host/ports (Laya default localhost:11435). No discovery or catalog-based model rejection.

Explicit call timeout wins over model then provider timeout. Seed TypeSafe/remote at the baseline 120s and local families at 600s; all overridable. Remove the single global timeout. Provider/model retry overrides resolve once in the same order. Shared prompt lookup supplies the built-in decision prompt unless decidr.luna-system-prompt or decidr.haiku-system-prompt overrides it for the corresponding model; each format still has one Llm implementation for every compatible provider.

Preflight checks the final URL and credential origin before key lookup. Changing base_url alone cannot rebind an inherited credential; configure the credential source for the new origin explicitly (a separate provider row is sufficient). Model reassignment uses only the new provider's key. Nonsecret loopback endpoints may be configured for controlled tests; they never authorize forwarding a remote credential. URL validation and key lookup happen once outside resend. Existing Logger injection remains unchanged and outside provider_keys; no second Logger or logger mutation, and production tools keep default logging.

config::select performs one preflight per call. The common log::setup supplies resolved Options/location and the existing injected keyring seam; caller constructors accept a grouped effect set and keep it private. The RetryPolicy data definition is shared in types: maximum sends, response classification rules and fallback settings; timeout comes from Selected and is copied into the per-call SendContext. m-1 supplies working baseline behavior and the fixed contracts; this sprint implements the configured/default data without changing those interfaces.

Use m-1 contract signatures without redefining them. model_catalog is a config-library operation over resolved rows, not repository/logger construction. Default policy data follows the independently owner-approved Rand 11:52 rule: retries Overloaded 503/529, RateLimited 429, ServerError other 5xx, Timeout 408/504 or transport timeout, and Network; never Authentication/Quota, with auth/quota checked first even on 429. max_sends defaults to 5; data is configurable, and ContextOverflow/Aborted/Other do not retry. Seed per-provider status/quota/backoff data in constants.rs; no status table in resend. No stale REQ0601 record update is a prerequisite; locked ANC-030 governs caller-supplied policy.

All owned files are under crates/sc-agent-config/. Shared dependencies/registry definitions, CLI/Python/catalog callers and types are already fixed by m-1 or integrated in m-6; do not edit them. Boundary tests drive fixed environment/settings and controlled keyring/timeout outcomes; redesign any test whose result depends on races, wall-clock timing, sleeps, event-loop ordering or load.

All changes land in sc-agent-config, architectural layer 1: settings, model/provider data and preflight are shared by both layer-3 callers, so this is their lowest shared legal layer.

Implement settings resolution and preflight once in sc-agent-config; both callers use those shared operations rather than copying them into another crate or tool.

A configured decision provider selects the existing Decision implementation for its wire format: SystemOne, OpenAI-compatible chat/completions or Anthropic-compatible Messages. All providers of a format share that implementation; adding a compatible provider adds only data.

This crate supplies only policy/default data; the calling layer passes resolved waits, limits and busy/quota rules into the shared types retry/holdoff algorithm. That algorithm contains no provider name, host or status-code table; the config defaults are not part of that control code.

### Governing records (Raptor-served)

### ADR-SAG-0020: Configuration has a shared scope and one scope per CLI, each global and per worktree

sc-agent ships two CLIs today, `decidr` and `sitr`. CLI launchers for other agent harnesses, such as Claude Code, Codex CLI, Hermes and pi-agent, will be added as their peers. Apps such as plan-anchor and judge-jev wrap a CLI the way a named agent (`.claude/agents/<agent>.md`) wraps a harness. Agent-level settings, for agents such as `lai`, `sai`, `sanity`, `plan-anchor` and `judge-jev`, will later be provided by the CLI launchers.

Before this decision, every CLI read one shared file pair, `~/.sc-agent/default.json` and `~/.sc-agent/local.json`, with `SC_AGENT__<KEY>` environment overrides. That layout has no per-CLI settings and no per-repository layer: two worktrees of one repository cannot hold different settings, and a setting meant for one CLI applies to all of them.

Configuration has two kinds of scope and two locations.

- The shared scope is the file `sc-agent.json`. It holds shared defaults for configuration-reading CLIs: the project/phase (ADR-SAG-0021), worker count, and optional local-runner settings. A CLI file may override those defaults.
- Each CLI that reads configuration has its own scope, the file `<cli>.json` named after the CLI: `decidr.json`, and the same pattern for every CLI added later. `sitr` reads no configuration.
- The global location is `~/.sc-agent/`, the user's home directory joined with `.sc-agent` on every platform, or the folder named by nonempty `SC_AGENT_HOME`. An explicit configuration directory takes precedence.
- The local location is `<worktree>/.sc/sc-agent/`, where `<worktree>` is the root of the git work tree the CLI runs in. It holds the same file names with the same keys.

The CLIs and the files each one reads are these:

| CLI | Global files | Local files | Environment prefix |
|---|---|---|---|
| `decidr` | `~/.sc-agent/decidr.local.json`, `~/.sc-agent/decidr.json`, `~/.sc-agent/sc-agent.json` | `<worktree>/.sc/sc-agent/decidr.local.json`, `<worktree>/.sc/sc-agent/decidr.json`, `<worktree>/.sc/sc-agent/sc-agent.json` | `DECIDR_`, plus `SC_PROJECT` |
| `sitr` | none | none | none |

Every CLI has a row, and every cell is filled; a CLI that reads no file of a kind says `none`. The table is updated when a CLI is added.

A setting is looked up in nine layers, and the first layer that sets it wins:

1. the CLI flag;
2. the environment variable;
3. the local `<cli>.local.json`;
4. the local `<cli>.json`;
5. the local `sc-agent.json`;
6. the global `<cli>.local.json`;
7. the global `<cli>.json`;
8. the global `sc-agent.json`;
9. the built-in default.

Model entries, `models.<alias>`, are set only in configuration files, layers 3 to 8: each is a structured row (REQ-SAG-0103) that a flag or flat environment variable cannot express. `<alias>` becomes the row's short name. A row's provider is one sc-agent already has.

Environment variables are named after the CLI: `DECIDR_<SETTING>`, with the parts of a nested key joined by a double underscore (`DECIDR_LAYA__PORT`). A setting with a wider audience than sc-agent may have its own name; the project/phase is `SC_PROJECT` (ADR-SAG-0021).

Configuration files are JSON.

### REQ-SAG-0013: Config bounds

Definitions: `workers` is the configuration setting for the worker count used to fan out a batch. Timeouts are time limits for operations, including individual requests. A `Duration` is a span of time represented by a time struct. A configuration setting is a named setting supplied by configuration, such as `workers`. An invalid setting value is a value that violates the applicable rules for the setting, such as `workers = 0`. A key is a secret used to authenticate a request. A positive count is a whole-number count greater than zero. Plain-http describes an endpoint using the `http` URL scheme. A loopback host is named or addressed through the requesting machine’s loopback interface.

The value of `workers` MUST be a positive count.

Timeouts MUST be represented as `Duration` values.

An invalid setting value MUST result in an error.

An error for an invalid setting value MUST identify the configuration setting with the invalid value.

A request to a plain-http endpoint on a non-loopback host MUST NOT carry a key.

Loading `workers = 0` fails with an error that identifies `workers`.

A request to a plain-http endpoint on a non-loopback host carries no key.

### REQ-SAG-0019: Configuration file locations and lookup order

Definitions: A CLI is an sc-agent command-line program that reads configuration, such as `decidr`; `<cli>` is its program name. `sitr` reads no configuration. The shared file is `sc-agent.json`. A CLI file is `<cli>.json` or its optional override file `<cli>.local.json`. The global folder is `~/.sc-agent/`, the user's home directory joined with `.sc-agent` on every platform, relocated to the folder named by `SC_AGENT_HOME` when that variable is nonempty. An explicit `--config-dir` (or wheel `config_dir`) takes precedence over that variable. `<worktree>` is the root of the git work tree containing the folder the CLI runs in. The local folder is `<worktree>/.sc/sc-agent/`. A layer is one source of a setting's value. The local-folder layers are layers 3, 4 and 5. A typed error is an error value (REQ-SAG-0016). The key path is the dotted path of a configuration key within its file, such as `laya.port`. The shared settings are the defaults for configuration-reading CLIs that `sc-agent.json` holds. A model request is a request that asks a model for a reply, as `decidr send` does. The settings table has one row per setting and the columns `path`, `value` and `source`. The source of a value is the layer it comes from, shown as the flag, the environment variable name, the file path or `default`. A missing-setting error is a typed error that names the setting and every layer that can set it. A local endpoint is a keyless provider that runs a local model, such as laya and decider; its address is its host and port. The failure location of a load error is the file path and the key path. A model entry is the configuration object `models.<alias>`; it adds a model row named `<alias>`.

When a required setting has no built-in default and no layer sets it, the CLI MUST return a missing-setting error.

Each configuration file MUST accept the shared settings.

A CLI file MUST accept that CLI's settings.

An unknown key in a configuration file MUST cause a typed load error.

The `cache` setting MUST default to `true`.

A model entry MUST add one row to the model table.

A local endpoint's address MUST be settable in configuration.

When the CLI does not run inside a git work tree, it MUST skip the local-folder layers.

Each CLI's `<cli> doctor` command, such as `decidr doctor`, MUST report the settings table.

In each row of the settings table, the `source` cell MUST show the source of that row's value.

`<cli> doctor` MUST report the path of every file in the nine layers.

For each file in the nine layers, `<cli> doctor` MUST report whether it exists.

When a CLI fails to load a configuration file, its error MUST name the failure location.

A CLI MUST NOT read another CLI's `<cli>.json`.

While it loads configuration, a CLI MUST NOT write to any configuration file.

`<cli> doctor` MUST NOT send a model request.

`<cli> doctor` MUST NOT write a file.

CLI run (`decidr doctor`): with `SC_AGENT_HOME` set, global files are read from that folder and doctor reports those paths; an explicit configuration directory overrides it.

CLI run (`decidr doctor`): with `workers` set to 4 in the global `decidr.json` and 2 in the local `decidr.json`, decidr uses 2 and reports the local `decidr.json` as its source.

Unit test (shared settings): with `project` set only in the global `sc-agent.json`, decidr uses it.

Unit test (missing setting): with a required setting set in no layer, the load fails with a missing-setting error.

Unit test (CLI file): a `decidr` setting in `decidr.local.json` is accepted.

Unit test (unknown key): an unknown key in the local `decidr.json` fails the load with a typed error naming that file and key path.

Unit test (work tree): outside a git work tree, a `.sc/sc-agent/decidr.json` in the current folder is not read.

CLI run (`decidr doctor`): with `"project": "phase-a"` in `<worktree>/.sc/sc-agent/decidr.json`, `decidr doctor` reports the row `project | phase-a | <worktree>/.sc/sc-agent/decidr.json`.

CLI run (`decidr doctor`): with `"project": "phase-a"` only in the local `sc-agent.json`, `decidr doctor` reports the `project` row with that file as its source.

CLI run (`decidr doctor`): doctor lists the path of each of the nine layers' files and whether each exists.

Unit test (load error): a malformed local `decidr.json` fails the load with an error naming that file.

Unit test (other CLI): a key in a `sitr.json` beside `decidr.json` does not reach decidr's settings.

Unit test (no write): loading configuration leaves every configuration file's bytes and modification time unchanged.

Unit test (doctor offline): `decidr doctor` run through its Rust entry point with a provider stub that fails on any request completes without calling the stub.

Unit test (doctor no write): `decidr doctor` run in an empty temporary home and work tree leaves both directory listings unchanged.

Unit test (model entry): with `"models": {"luna": {"provider": "nous", "id": "openai/gpt-6.1-luna", "released": "2026-11-20"}}` in the global `sc-agent.json`, the model table has a `luna` row with id `openai/gpt-6.1-luna` and provider `nous`.

Unit test (local endpoint): with `laya.host` set to another computer's address in the global `sc-agent.json`, the resolved laya endpoint uses that host.

Unit test (cache default): with no `cache` set in any layer, the resolved `cache` setting is `true`.

### REQ-SAG-0020: Configuration environment variable names

Definitions: A CLI is one of sc-agent's command-line programs that reads configuration, such as `decidr`.

When a CLI loads configuration, a value set by an environment variable MUST pass the same validation as the same value set in a configuration file.

When an environment value fails validation, the error MUST include the name of the environment variable that set the value.

When an environment value is valid JSON, it MUST be parsed as JSON.

When an environment value is not valid JSON, it MUST be taken as a string.

A CLI MUST NOT read a setting from another CLI's prefix.

With `DECIDR_LOG_ROOT=/tmp/x` set, `decidr doctor` reports the fixed log root as the value `log_root: "/tmp/x"`, separately from configuration settings (ADR-SAG-0021).

With `DECIDR_WORKERS=0` set, decidr exits with an error naming `DECIDR_WORKERS`, and with `"workers": 0` in the local `decidr.json` it exits with the same check's error naming that file and `workers`.

A unit test sets `DECIDR_LAYA__HOST=1` and checks the load fails the string host validation, and sets `DECIDR_LAYA__HOST="h"` and checks the host is `h`.

A unit test sets `workers` under another CLI's prefix and checks decidr's loaded `workers` keeps its default.

### REQ-SAG-0021: The project/phase setting is required and shared

Definitions: The project/phase is the name of the project or phase a session belongs to, a block of time related to major changes. Its setting is named `project`. The layers are those of REQ-SAG-0019. The project layers are the layers of REQ-SAG-0019 that can set `project`. The PyO3 bindings are the `sc_agent` Python module of `sc-agent-py`. A typed error is an error value (REQ-SAG-0016). A session write is a call that would write a session. A built-in default is the value that layer 7 of REQ-SAG-0019 gives a setting that no other layer sets.

The `project` setting MUST be resolved through every project layer.

The PyO3 bindings MUST take `project` from the first project layer that sets it.

In the PyO3 bindings, a `project` argument MUST take the place of the `--project` flag layer.

A session with no project/phase MUST be refused with an error.

When no project layer sets `project`, a session write MUST NOT send a session.

When no project layer sets `project`, a session write MUST NOT write a session.

`project` MUST NOT have a built-in default.

With `"project": "phase-c"` in the global `sc-agent.json` and nothing else, decidr sessions are filed under project `phase-c`.

With `SC_PROJECT=phase-d` and `"project": "phase-c"` in the local `sc-agent.json`, sessions are filed under `phase-d`.

With `--project phase-e`, sessions are filed under `phase-e` whatever the environment and files set.

With no layer setting it, a decidr request fails with the typed error, nothing is sent, and no session row is written.

### REQ-SAG-0102: Model catalog: built-in and configured model rows

Definitions: `sc-agent` is the program this record governs. The model table is the list of models built into `sc-agent`, together with the rows configuration adds. Each row has a short name, a fixed model id, a release date and a provider. A built-in model is a row built into `sc-agent`, not added by configuration.

A short name MUST resolve to its newest row in the model table, unless a configured model entry for that name overrides it (REQ-SAG-0019).

A unit test verifies that, with a configuration row added, the built-in rows are sorted by release date, newest first, and the configuration row is selected for its short name.

A unit test verifies that, of two rows sharing a short name, the short name resolves to the row with the later release date.

### REQ-SAG-0103: Provider and model are separate

Definitions: sc-agent is this project's client library and command-line tool that sends model requests. A provider is the service a request is sent to, such as OpenRouter, Nous, Together, OpenAI or Anthropic. A model is what that provider runs. A model id is the name a provider uses for a model, such as `anthropic/claude-haiku-5.5` at OpenRouter. A short name is the name a caller uses for a model, such as `haiku`. The model table is the list of models sc-agent can send to, one row per model and provider (REQ-SAG-0102). A key is the secret credential a provider requires before it accepts a request.

A model-table row MUST store its provider in a field separate from its model.

A request MUST carry the model id stored in the selected model-table row.

Unit test: every model-table row stores its provider in a field separate from its model.

Unit test: a short name served by two providers is the same string for both rows.

Unit test: the short name `haiku` selects the same model through two different providers, and each sends its own id: `claude-haiku-5-5` through `anthropic` and `anthropic/claude-haiku-5.5` through `openrouter`.

Unit test: with `openrouter` configured for `haiku` and the `anthropic` key also found, a `haiku` request goes to `openrouter`.

### REQ-SAG-0401: Credential resolution order and keyring defaults

Definitions: A *provider* is an endpoint that serves a model; a provider that names a credential-variable name has a key that `sc-agent` resolves, and a keyless provider (a local model) has none. A *credential* is the API key for one provider. A *credential-variable name* is the name of the environment variable that holds a provider's credential. The *keyring service* and the *keyring account* are the two components that identify a provider's entry in the platform keyring. The *resolution order* is the process environment, then the repository-root `.env` file, then the platform keyring (the OS credential store: Keychain on macOS, Credential Manager on Windows, Secret Service on Linux). A credential is *present* in a source when the source holds a value under the provider's credential-variable name; a blank platform-keyring value counts as absent. The *current OS account* is the user name of the operating-system user running the process.

`sc-agent` MUST resolve a key from the sources in the resolution order.

`sc-agent` MUST use the credential from the first source in the resolution order in which the credential is present.

The keyring service MUST be that provider's credential-variable name.

The keyring account MUST be the current OS account.

With a valid key in the environment, a different valid key in the repository-root `.env` and another in the keyring, the environment key is used; with none in the environment, the `.env` key is used; with neither, the keyring key is used.

### REQ-SAG-0801: Local decision runners come from configuration

Definitions: The Jev API is the request and reply format of TypeSafe's Jev decision service (ADR-SAG-0001). A local decision runner is a daemon on the user's machine or network that serves a decision model through the Jev API. sc-agent has two, `laya` and `decider`. A runner's network address is its host and port. A decision model is a model that `sc-agent` can send a decision request to. The 4b decider model is the `decider-4b-v2.1` row. A local model is a model-table row whose model is served by a local decision runner. A paid API is a provider that needs an API key; its key is sent only to the provider's built-in endpoint.

Each local decision runner's network address, other than its family's default, MUST come from configuration.

Each local decision runner MUST be selectable by its name wherever a decision model is selected.

Configuration MUST be able to add a local model that runs on another computer.

A unit test sets `laya.host` and `laya.port` in configuration and checks the request goes to them with no rebuild.

A unit test finds a fixed model id in the model-table row of every local decision runner model.

A unit test resolves `decider` to the 4b decider row.

A CLI run of each command that selects a decision model accepts `--model laya` and `--model decider`.

A unit test with a stub local runner checks that the request it receives is in the Jev API format.

A unit test sends to a local model row added in configuration with another computer's host and checks the request reaches that host.

A search of the whole workspace, outside tests, finds no host or port literal for a local runner.

A unit test with configuration naming another endpoint for a paid provider checks that the provider's key is still sent only to its built-in endpoint.

## Acceptance

## Acceptance Criteria
boundary:sc-agent-config — target crate tests/lints pass for add/override/reassign provider/model rows, all aliases/families, newest default Jev, no concrete hard-coded local IDs, supplied-field overlay precedence, timeout order, built-in/prompt overrides, origin-bound credential preflight and typed keyring outcomes. Foreign base override does not receive the old key; reassigned model uses its new provider key. Test policy values and caller-supplied overrides with deterministic inputs. Contracts unchanged; no path outside this crate is edited.

## Validation
- cargo test --workspace --all-features
- cargo fmt --check --all
- cargo clippy --workspace --all-targets --all-features -- -D warnings
- sc-lint lint sc-boundary --config sc-lint.toml
- python3 scripts/gate/rewrite.py while retained


## Notes

Dilution-test candidate for the sc-agent-config work currently carried by m-1; not a new bead or a claim of implementation completion. The same layer-1 contract has no ownership of other crates.
