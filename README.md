# sc-agent

sc-agent provides one synchronous Rust core for decision requests, provider selection, credentials, cancellation and session logging, plus syntax queries through tree-sitter.

It ships the `decidr` and `sitr` CLIs and one Python wheel, `sc-decidr` (`sc_agent.decidr` and `sc_agent.sitr`).

Documentation, CLI reference and release announcements: https://randlee.github.io/sc-agent/

## Install

For Python 3.11 or newer, install the wheel containing both the decision and syntax-query APIs:

```bash
pip install sc-decidr
```

Import decision APIs from `sc_agent.decidr` and syntax-query APIs from `sc_agent.sitr`. Building from the source distribution requires Rust; dependencies are fetched from crates.io.

Install the `decidr` and `sitr` binaries from a matching platform archive on [GitHub Releases](https://github.com/randlee/sc-agent/releases), or use a package manager. Release archives need no Rust toolchain. `cargo install` requires the workspace `rust-version`.

| Channel | Install command |
|---|---|
| Homebrew | `brew install randlee/tap/decidr` |
| Scoop | `scoop bucket add randlee https://github.com/randlee/scoop-bucket`, then `scoop install randlee/decidr` |
| WinGet | `winget install --id randlee.decidr --exact` |

Each binary package includes both CLIs. Channel names are declared in [the release manifest](release/publish-artifacts.toml).

### Migrating from the separate sitr wheel

PyPI `sitr` 0.2.9 was the last separate sitr wheel. Replace it with the combined wheel:

```bash
pip uninstall sitr
pip install sc-decidr
```

Use `import sc_agent.sitr` for Python queries. Install the `sitr` CLI from the binary release archives or package managers above.

## The CLIs

```bash
decidr send --model jev --project my-project --agent-role judge --input request.json
decidr send --batch --model haiku --project my-project --agent-role judge --input requests.jsonl
decidr models
decidr doctor
sitr languages
sitr queries
sitr queries --language rust
sitr query structs crates/sc-treesitter
sitr query --query '(struct_item) @item' input.rs
sitr query --query-file search.scm --language rust src/
```

- `decidr send` reads JSON from `--input` or stdin; `--batch` reads JSONL and returns one JSON array of indexed results. Single sends return one tagged JSON result.
- `--model` accepts a short name or model id. Provider selection follows the model table and available credentials; configured provider rows can add local or remote endpoints.
- `--workers` controls batch concurrency; `--timeout-secs` sets the request timeout. Images and long-context CLI flags are not exposed.
- `models` reports the built-in provider tables. `doctor` reports configuration values, sources, layer-file paths/existence and the fixed log root without sending or writing files.
- `--config-dir PATH` selects the global configuration directory; the default is `~/.sc-agent/`.

Ctrl-C or SIGTERM cancels unfinished work. Cancellation returns a typed error and exit status 1; success exits 0. There is no third-interrupt escape.

## Python

```python
from sc_agent import decidr, sitr

with decidr.Run(tool="my-tool", model="haiku", project="my-project", agent_role="judge") as run:
    line = run.send(request_json)
    lines = run.send_batch(requests)
sitr.languages()
```

The wheel exposes decision calls, digests, cancellation and sitr queries. Calls return tagged success or error values. `decidr.Run(general_log=...)` accepts a native Logger obtained with `decidr.logger(name)`; the generated client creates one named Logger and injects it into its decision and sitr calls. Call `run.cancel()` to cancel its unfinished calls. A keyboard interrupt cancels unfinished work and returns a cancellation error.

## Configuration, keys and logs

- **Configuration:** first value wins: CLI flag, environment variable, local `decidr.local.json`, local `decidr.json`, local `sc-agent.json`, global `decidr.local.json`, global `decidr.json`, global `sc-agent.json`, built-in default. Local files live in `<worktree>/.sc/sc-agent/`; global files live in `~/.sc-agent/`, relocated by `SC_AGENT_HOME` or an explicit `--config-dir`/wheel `config_dir`. `SC_PROJECT` sets project/phase; other variables use names such as `DECIDR_WORKERS`. Configuration files can add model rows under `models.<alias>`. For example, `{"models":{"jev":{"provider":"typesafe","id":"jev-1.14.0","released":"2026-01-01"}}}` adds a row with the short name `jev`. A configured name wins over the built-in table (`jev` is `jev-latest` unless configured), so new or replacement models need no code change. Provider rows contain `base_url` and `wire`, with optional key and timeout settings. `decidr doctor` reports values, sources and layer-file paths/existence without sending a request.
- **HTTP proxies:** Local runners use the environment proxy settings. Add `localhost,127.0.0.1,::1` to `NO_PROXY` to connect to local runners directly.
- **Keys:** read from the environment, then the repository-root `.env`, then the OS keyring; the first source that has the key wins. An attached key is redacted from all error text.
- **Logs:** the fixed root is `~/.sc-agent/`, with a `<NAME>_LOG_ROOT` environment override for tests; it is not a configuration setting. General logs are `logs/<name>.log.jsonl`, rotated by sc-observability. Session rows are written to one SQLite database per computer, `~/.sc-agent/sessions.sqlite3` (`SC_AGENT_HOME` relocates it; `--config-dir`/`config_dir` does not), and are never rotated or pruned.

## Workspace

| Crate | Purpose |
|---|---|
| `sc-agent` | Shared decision, provider, configuration, credential and logging logic |
| `decidr` | Decision CLI |
| `sc-treesitter` | Grammar and query library |
| `sitr` | Syntax-query CLI |
| `sc-agent-py` | Python wheel `sc-decidr`, exposing `sc_agent.decidr` and `sc_agent.sitr` |

There is no async runtime: the workspace is synchronous and uses no tokio.

## Build and test

```bash
cargo test --workspace --all-features
```

```bash
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

Build the Python wheel with maturin from `crates/sc-agent-py`.

## Docs

- `docs/requirements/` and `docs/nfr/`: requirements (REQ-SAG-*, NFR-SAG-*).
- `docs/adr/`: architecture decisions (ADR-SAG-*).
- `docs/plans/`: phase plans and sprint docs.

## License

MIT. See [LICENSE](LICENSE).
