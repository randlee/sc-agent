# sc-agent v0.5.1 — Structural search from the `sitr` CLI, and one `Run` per command

**Released:** December 25, 2026 · **Tag:** `v0.5.1` · **Previous stable:** `v0.4.1` (November 25, 2026)

**Install:**
`pip install sc-agent` (Python 3.11+, one wheel with `sc_agent.decidr` and `sc_agent.sitr`) ·
`brew install randlee/tap/decidr` ·
`scoop install randlee/decidr` ·
`winget install --id randlee.decidr --exact` ·
platform archives, no Rust toolchain needed, on [GitHub Releases](https://github.com/randlee/sc-agent/releases/tag/v0.5.1)

[README](https://github.com/randlee/sc-agent/blob/main/README.md) · [CHANGELOG](https://github.com/randlee/sc-agent/blob/main/CHANGELOG.md) · [Release v0.5.1](https://github.com/randlee/sc-agent/releases/tag/v0.5.1) · [Docs](https://randlee.github.io/sc-agent/)

v0.5.1 is a breaking release, and the first published release of the 0.5 line —
`0.5.0` existed only as a release candidate, so everything in it ships here. Two
changes carry most of the weight: `sitr query` becomes a real structural search
over files and directories, and decision calls move to one `Run` object per
command with configuration carrying the model and provider decision.

## What ships

- **`sitr query` searches by structure.** A built-in name, `--query`, or
  `--query-file`, followed by files or directories. The grammar is inferred from
  each file extension; each match returns its path, line range, text and captures.
- **One `Run` per command** in Rust and Python, replacing the module-level
  `send` / `send_batch` surface and the `--provider` flag.
- **`models` is a row list, not a map.** Each row names a provider and model,
  requires a `released` date, and every provider row requires `base_url`.
- **Configuration is layered and format-flexible.** JSON, TOML or YAML, read
  through `sc-config` 0.5.2 from crates.io.
- **Proxy support is opt-in, and endpoints stay global.** A proxy is off by
  default, loopback is never proxied, and a repository-local config file may not
  set a provider endpoint or a key variable.

---

## Agent-run author (decision API consumer)

**As an agent-run author, I want one `Run` object per command that owns provider selection, credentials, cancellation, timeouts and session logging, so that every decision call in my agent goes through one configured and cancellable path.**

The module-level API is gone. A command creates a `Run`, and each decision is a
send on it; the Run resolves the provider from the model table and the available
credentials, applies its timeout and worker limits, and writes the session row.
The Python module-level `send`, `send_batch`, `Cancel` and the `provider=`
argument are removed, as is the CLI's `--provider` flag — select providers in
model configuration instead, and set timeouts on the Run or on a provider row.

Model configuration changed shape: `models` is now a list of rows rather than a
map keyed by name. A row names a provider and a model, requires its `released`
date, and every provider row requires `base_url`. Rows from the global, local and
environment layers are combined, and a more specific layer replaces a row with
the same short name and provider. The seed `decider_4b` / `decider_2b` rows are
gone, so a local decider is now something you configure explicitly rather than
something the crate seeds for you. The unused top-level `timeout_secs` setting is
removed rather than silently ignored: configuration that still sets it is
rejected at load.

Two boundaries are now enforced rather than suggested. Provider endpoints and key
variables are a global-only decision — a repository-local configuration file may
not set either, so a cloned repo cannot redirect credentials or traffic. Proxy
use is opt-in: off by default, never applied to loopback, and set globally. Code
that used `RunArgs`, `Runner`, `ModelEntry`, `KeyringError`, `key`, `workers`,
`PROVIDERS`, `Provider`, `Wire` or `TYPESAFE` from `sc_agent` needs a direct
`sc-agent-config` dependency; those items moved to `sc_agent_config` without
re-exports.

## Operator running `decidr` and `sitr`

**As an operator, I want to search a source tree by syntax structure from the command line, so that I can find every match of a shape I care about without writing a harness around a query library.**

`sitr query` is the headline of this release. It takes a built-in query name,
`--query` for inline tree-sitter source, or `--query-file` for a `.scm` file, and
then files or directories: `sitr query structs crates/sc-treesitter`,
`sitr query --query '(struct_item) @item' input.rs`,
`sitr query --query-file search.scm --language rust src/`. The grammar is inferred
from each file's extension, directories are walked, and each match comes back with
its path, line range, matched text and captures — per-match results instead of one
opaque blob. `sitr languages` lists the grammars, and `sitr queries` reports each
built-in query with its language and description, not just its name and text.

Configuration files may now be JSON, TOML or YAML, so a TOML config no longer
needs a conversion step before `decidr` or `doctor` reads it. `decidr doctor`
still sends nothing: it reports configuration values, their sources, layer file
paths and existence, and the fixed log root.

## Python developer

**As a Python developer, I want the same `Run` and `Logger` model the Rust side uses, so that my Python decision calls are configured, logged and cancelled exactly like a native consumer's.**

The wheel now exports native `Run` and `Logger` classes plus `TYPESAFE`,
`provider_keys()` and `models()`; decision APIs import from `sc_agent.decidr`.
Invalid Python calls return `sc_agent.invalid_option` rather than raising, which
keeps one error convention across the binding. Error identifiers change from
`sc_agent_py.*` to `sc_agent.*` with the same suffix, so callers that match on the
old strings need to update them. There is still one wheel, `sc-agent`, containing
both `sc_agent.decidr` and `sc_agent.sitr`.

## Consumer-template maintainer (plan-anchor, judge-jev) — niche

**As a consumer-template maintainer, I want the generated client template to track the current Python surface, so that consumers I regenerate do not carry a removed API.**

Render `consumer.py.j2` from the installed 0.5.1 wheel: it uses `Run` and the
`Logger` handle, not module-level sends, and it matches on `sc_agent.*` error ids.

## Rust plugin author (`sc-treesitter` consumer) — niche

**As a Rust plugin author, I want `sc-treesitter` to report its own errors, so that I depend on the query crate without taking a dependency on the agent error type.**

`sc-treesitter` public functions now return its own `Error` instead of
`sc_agent::Error`.

---

## Compatibility and migration

- `pip uninstall sitr` then `pip install sc-agent` if you still install the old
  separate wheel; import `sc_agent.sitr` for Python queries.
- Rewrite `models` tables as row arrays, add the required `released` dates and
  `base_url` values, and delete any `timeout_secs` at the top level of a config.
- Replace `send` / `send_batch` / `Cancel` / `provider=` with a `Run`.
- Match on `sc_agent.*` error ids; add `sc-agent-config` to Rust consumers that
  used the moved items.

Behavioral notes worth knowing: a session row is written only for a successful
model call, redirects are never followed with provider credentials attached, and
decision answers are validated against their answer schema before they are
returned.

## About these persona sections

sc-agent has no `user-stories.md` in the SC persona SSOT tree
(`~/github/hendrix/alpha-prime/sc-agent/`), so the sections above follow the
audiences the repository itself documents — decision-API consumers, CLI
operators, Python consumers, generated-consumer template maintainers, and
`sc-treesitter` consumers. That SSOT gap is tracked here rather than papered over.
