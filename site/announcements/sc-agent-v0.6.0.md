# sc-agent v0.6.0 — macOS binaries without Python, and the 0.4.1 call surface back

**Released:** December 26, 2026 · **Tag:** `v0.6.0` · **Previous stable:** `v0.5.1` (December 25, 2026) · **Patched by:** `v0.6.3` — install that instead; see the bug-fix notes below

**Install:**
`pip install sc-decidr` (Python 3.11+, one wheel with `sc_agent.decidr` and `sc_agent.sitr`) ·
`brew install randlee/tap/decidr` ·
`scoop install randlee/decidr` ·
`winget install --id randlee.decidr --exact` ·
platform archives, no Rust toolchain needed, on [GitHub Releases](https://github.com/randlee/sc-agent/releases/tag/v0.6.0)

[README](https://github.com/randlee/sc-agent/blob/main/README.md) · [CHANGELOG](https://github.com/randlee/sc-agent/blob/main/CHANGELOG.md) · [Release v0.6.0](https://github.com/randlee/sc-agent/releases/tag/v0.6.0) · [Release v0.6.3](https://github.com/randlee/sc-agent/releases/tag/v0.6.3) · [Docs](https://randlee.github.io/sc-agent/)

v0.6.0 closes the gap v0.5.1 opened. Three cuts sit between them — the 0.5.2 packaging
cut, `prerelease/v0.5.3` and `release-candidate-v0.6.0` — and the two changes that
matter are a packaging one and a compatibility one. The macOS `decidr` and `sitr`
binaries no longer need Python installed to run, and the Python wheel publishes on
PyPI as `sc-decidr` again with 0.4.1's root calls (`send`, `send_batch`, `Cancel`,
`logger`, `log`, `flush`, `digest`) and the consumer template intact alongside the new
`Run` API.

The breaking surface that v0.5.1 announced has not moved. The CHANGELOG's breaking list
remains written against the last published 0.4.x surface, so existing 0.4.1 callers
still follow the v0.5.1 migration notes; v0.6.0 adds the compatibility means to do it
incrementally rather than in one rewrite.

## What ships

- **macOS binaries are self-contained.** `decidr` and `sitr` in the macOS archives link
  no Python runtime: on `aarch64-apple-darwin`, `otool -L` reports only `libSystem`,
  `Foundation`, `Security`, `CoreFoundation` and `libiconv`.
- **The wheel returns to `sc-decidr`.** `pip install sc-decidr` yields `sc_agent`; the
  empty `sc-decidr` forwarding release is dropped rather than bumped.
- **0.4.1's root calls are back.** `send`, `send_batch`, `Cancel`, `logger`, `log`,
  `flush` and `digest` are importable from `sc_agent` again, on the same `Run` engine.
- **`send` and `send_batch` accept every `Run` option** plus their 0.4.1 keywords except
  `provider`; `tool` defaults to `decidr`, `cache` to `False`, and `Run` accepts `cancel=`.
- **`Run.close()`** ends a run and returns a close or logger-shutdown failure as a value;
  `send` and `send_batch` return that failure as their result.
- **`sc-config` 0.5.2 from crates.io** carries configuration loading for source builds.

---

## Operator running `decidr` and `sitr` on macOS

**As an operator, I want the shipped macOS binaries to run on a machine with no Python installation, so that installing a decision and syntax-query CLI does not drag a language runtime onto every host I manage.**

This is the release's headline for anyone who installs `decidr` or `sitr` from a tarball,
Homebrew, Scoop or WinGet. The macOS binaries previously carried a Python dependency
that made a standalone install fail on a clean host — a laptop without a Python
toolchain, a CI runner image, or a minimal container. In 0.6.0 they do not: the
`aarch64-apple-darwin` archive's `decidr` and `sitr` both report version `0.6.0` and
link only system libraries, with no Python framework in the load commands.

Nothing about the command surface changes here. `decidr send`, `decidr doctor`,
`sitr query`, `sitr languages` and `sitr queries` behave as v0.5.1 documented them,
including per-match structural search results and the rule that `doctor` sends nothing.
An operator upgrading from 0.5.1 gets the same CLIs on a narrower dependency footprint;
an operator who could not install the 0.5.1 macOS archive at all can now install this one.

The package-manager channels are unchanged and ship the same pair of binaries:
`brew install randlee/tap/decidr`, `scoop install randlee/decidr`, and
`winget install --id randlee.decidr --exact`. The version-suffixed release manifest in
`release/publish-artifacts.toml` still declares the channel names.

## Python developer

**As a Python developer, I want the `sc-decidr` wheel on PyPI with 0.4.1's root calls still importable, so that I can upgrade to the `Run` engine without rewriting every call site in one pass.**

The wheel publishes on PyPI as `sc-decidr` again and imports as `sc_agent`. The empty
`sc-decidr` forwarding release is dropped rather than carried forward. Inside, 0.4.1's
root calls — `send`, `send_batch`, `Cancel`, `logger`, `log`, `flush` and `digest` —
are available and are served by the same `Run` engine as the `sc_agent.decidr` API, so a
module that still calls `send()` keeps working while new code moves to `Run`.

`send` and `send_batch` now accept every `Run` option as well as their 0.4.1 keywords,
with `provider` as the sole exception: provider selection belongs to model
configuration, and `provider=` still returns `sc_agent.invalid_option` from `send` and
raises `TypeError` from `Run(...)`. `tool` defaults to `decidr` and `cache` to `False`,
and `Run` accepts `cancel=`. `Run.close()` ends a run and returns a close or
logger-shutdown failure as a value, and `send` / `send_batch` return that failure as
their result rather than raising — consistent with the return-value convention the
binding has used since 0.4.0.

The breaking Python changes from v0.5.1 are unchanged and still apply: decision APIs
import from `sc_agent.decidr`, error IDs start with `sc_agent.` rather than
`sc_agent_py.`, and the argument errors listed in the v0.5.1 notes still raise
`TypeError`. Install with `pip install sc-decidr` on Python 3.11 or newer; building from
the source distribution needs Rust and resolves dependencies from crates.io, including
`sc-config` 0.5.2.

## Agent-run author (decision API consumer)

**As an agent-run author, I want the 0.4.1 calling conventions to compose with the `Run` options, so that my agent's decision calls stay configured, logged and cancellable without me maintaining two call paths.**

0.4.1 code and 0.5.x code had drifted into two different shapes: 0.4.1 called module-level
`send` with keywords, 0.5.x created a `Run`. 0.6.0 makes the first a subset of the
second — `send` and `send_batch` take every `Run` option, so timeouts, worker limits,
cancellation and logging can be set on a call that still uses the 0.4.1 keyword form.
`tool` defaulting to `decidr` and `cache` to `False` keeps existing scripts' behaviour,
and `Run(cancel=...)` gives the object a cancellation handle at construction instead of
only through `Cancel`.

For Rust consumers, the moved items are still moved: `RunArgs`, `Runner`, `ModelEntry`,
`KeyringError`, `key`, `workers`, `PROVIDERS`, `Provider`, `Wire` and `TYPESAFE` live in
`sc_agent_config` without re-exports, so a crate using them needs a direct
`sc-agent-config` dependency. Source builds resolve that crate from crates.io at 0.5.2,
which means a build no longer needs a path patch or a vendored copy of the config engine.
One session database per computer, one loopback rule for provider key endpoints, and the
provider-aware reply cache key are all as v0.5.1 described them.

## Consumer-template maintainer (plan-anchor, judge-jev) — niche

**As a consumer-template maintainer, I want the generated consumer template to keep 0.4.1's root calls, so that regenerating a consumer does not force a rewrite of its call sites on the same upgrade.**

Render `consumer.py.j2` from the installed 0.6.0 wheel. The template keeps the 0.4.1 root
calls, which are present again at `sc_agent`, so a regenerated consumer compiles against
the wheel without adopting `Run` first. Adopt `Run` when the consumer is ready; the
template does not force the ordering.

## Rust plugin author (`sc-treesitter` consumer) — no impact

`sc-treesitter`'s error type did not change in this release; it still returns its own
`Error` rather than `sc_agent::Error`, as v0.5.1 introduced. No action for this persona.

---

## Compatibility and migration

- **Upgrading from 0.5.1:** nothing to change in code. Reinstall the wheel or archive to
  pick up the Python-free macOS binaries and the restored root calls.
- **Upgrading from 0.4.1:** apply the v0.5.1 migration — rewrite `models` tables as row
  arrays with `released` dates and `base_url` values, remove top-level `timeout_secs`,
  replace `provider=` with model configuration — and use the restored root calls to do it
  incrementally.
- **Python install name:** `pip install sc-decidr`. Import `sc_agent.decidr` for decision
  APIs and `sc_agent.sitr` for syntax queries; the root module keeps 0.4.1's calls.
- **Session state:** one database per computer at `<global folder>/sessions.sqlite3`
  (`SC_AGENT_HOME`, else `~/.sc-agent`). 0.4.1's `sessions.jsonl` files are not imported.
  A test that opens a `Run` must set `SC_AGENT_HOME` to a temporary folder.
- **Rust:** add `sc-agent-config` where the moved items are used; `SESSION_DB_PATH` is
  `SESSION_DB_FILE`, and `CacheKey` carries a `provider` field.

---

## Bug-fix notes — v0.6.2 (prerelease) and v0.6.3 (December 26, 2026)

**v0.6.0 shipped a bug: an unanswered OS keychain prompt no longer had a time limit. Install
`v0.6.3`, not `v0.6.0` or `v0.6.2`.**

**v0.6.3 — the bounded keychain wait is back.** A decision call that needs a secret from the OS
keychain waits at most 15 seconds for the prompt to be answered, then returns
`secrets.keyring_timeout` with guidance to approve access or set the key. In 0.6.0 the wait was
unbounded, so a headless host, a locked keychain or an unanswered prompt left the call hanging
instead of failing; that is the one change in this cut, and it is the reason every install line in
this announcement resolves to 0.6.3.

**v0.6.2 — one breaking Rust API change.** `sc_agent_log::repository` now accepts `Option<&Path>`:
pass `None` to use the working directory. 0.6.2 was cut as a prerelease and never became the stable
release, so a Rust consumer moving from 0.6.0 straight to 0.6.3 still needs this change — add the
argument, or pass `None` where the working directory is what you meant.

Upgrade path: from 0.6.0 or a 0.6.x prerelease, reinstall the wheel or archive to pick up 0.6.3;
from 0.4.1, follow the migration below and land on 0.6.3 rather than 0.6.0. Nothing in the 0.6.0
feature set described above changes — the wheel still publishes as `sc-decidr` at 0.6.3 with
0.4.1's root calls, the macOS binaries still link no Python, and the configuration, provider and
session-database contracts are exactly as documented here.

## About these persona sections

sc-agent still has no `user-stories.md` in the SC persona SSOT tree
(`~/github/hendrix/alpha-prime/sc-agent/`), so the sections above follow the audiences
the repository itself documents — CLI operators, Python consumers, decision-API
consumers, generated-consumer template maintainers and `sc-treesitter` consumers. That
SSOT gap is tracked here rather than papered over, as it was in the v0.5.1 announcement.

---

**Update, December 28, 2026 — this release has a known defect; upgrade to v0.6.3 or later.**
The 0.6.0 binaries wait on an unanswered OS keychain prompt with no time limit, so a locked
or approval-pending keychain hangs a decision call instead of failing it. `v0.6.3` restored a
15-second bound that returns `secrets.keyring_timeout`, and `v0.6.4` carries the fix forward.
See the [v0.6.4 announcement](sc-agent-v0.6.4.md) for the current release.
