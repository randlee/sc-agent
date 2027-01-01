# sc-agent v0.6.5 — C# and C built-in queries for `sitr`, a reviewed privacy policy, and a tag gate that reads it

**Released:** January 1, 2027 · **Tag:** `v0.6.5` · **Previous stable:** `v0.6.4` (December 28, 2026) · **Last announced:** `v0.6.4` (December 28, 2026)

**Install:**
`pip install sc-decidr` (Python 3.11+, one wheel with `sc_agent.decidr`, `sc_agent.sitr` and `sc_agent.judging`) ·
`brew install randlee/tap/decidr` ·
`scoop install randlee/decidr` ·
`winget install --id randlee.decidr --exact` ·
platform archives, no Rust toolchain needed, on [GitHub Releases](https://github.com/randlee/sc-agent/releases/tag/v0.6.5)

[README](https://github.com/randlee/sc-agent/blob/main/README.md) · [CHANGELOG](https://github.com/randlee/sc-agent/blob/main/CHANGELOG.md) · [Release v0.6.5](https://github.com/randlee/sc-agent/releases/tag/v0.6.5) · [Docs](https://randlee.github.io/sc-agent/) · [Privacy policy](https://randlee.github.io/sc-agent/privacy/decidr/)

Nothing in this release changes a call site. The decision API, the CLI surface and the Rust
public surface are as v0.6.4 described them; `sitr` gains four queries, the repository gains a
published privacy policy, and the release tooling now refuses to tag a prerelease whose
previously reviewed code has changed without a fresh review.

## What ships

- **Four new `sitr` built-in queries** — C `function-declarations`; C# `classes`,
  `interfaces` and `records`. `PREDEFINED` now carries 24 entries across `c`, `csharp`,
  `python` and `rust`.
- **Documented limits, pinned by tests** — `crates/sc-treesitter/tests/matches.rs` now asserts
  the blind spots each description claims, so a description cannot drift from the query it
  describes.
- **A published decidr privacy policy** — `docs/privacy/decidr-privacy.md` as the source and
  `site/privacy/decidr/index.html` as the rendered page at
  [randlee.github.io/sc-agent/privacy/decidr/](https://randlee.github.io/sc-agent/privacy/decidr/),
  effective December 31, 2026, covering 0.6.4 and later versions.
- **`release/privacy-review.toml` and a gate that reads it** — `scripts/prerelease_tag.py` now
  fails a prerelease tag with `prerelease.privacy_review` or `prerelease.privacy_not_published`
  before it selects a version.
- **CHANGELOG repair** — the 0.6.4 notes sit under a `0.6.4` heading; they had been left under
  `Unreleased` because the prerelease commit that adds the heading never merged back.

---

## Code-search consumer running `sitr query`

**As a code-search consumer, I want built-in structural queries for C# types and C function declarations, so that I can find classes, interfaces, records and prototypes in a polyglot tree without hand-writing tree-sitter S-expressions.**

`sitr query classes src/` and `sitr query interfaces src/` and `sitr query records src/` are new
for C#. Each returns the type name with the doc comment or comment block above it, even across
blank lines and including a comment that ends the line before it — the same comment attachment
the existing C# `enums`, `structs`, `struct-fields` and `variants` queries do. Nested classes are
listed; a partial class or partial interface is listed once per part, so a type split over three
files appears three times with three file/line pairs. `records` covers `record`, `record class`
and `record struct`; `structs` still lists record structs too, so one record struct can appear
under both names. Generated types are invisible to all of them — a source generator's output is
not in the tree the parser reads.

For C, `sitr query function-declarations src/` returns declarations rather than definitions:
prototypes with their name and their leading comments. A declaration that names several functions
is listed once per name. Function definitions are deliberately out of scope — the query matches
`declaration` nodes, so a function with a body is not returned — as are function pointers,
functions returning a function pointer, and declarators with three or more pointers. The
description now names the failure mode that matters in C: a macro the parser does not know can
swallow a declaration or cut off the start of its text, exactly as in
`MYLIB_API struct foo *f(void)`, where the export macro is not expanded.

`crates/sc-treesitter/tests/matches.rs` gained fixtures for each of the four, and — with the same
commit series — fixtures that assert the limits the descriptions state. That second part is the
one worth knowing about: "three or more pointers" and "a partial class is listed once per part"
were prose before, and are now failing tests if the query stops behaving that way.

## Release engineer cutting a prerelease

**As a release engineer, I want the prerelease tag script to refuse a tag when the code has changed since the last privacy review, so that a shipped binary cannot carry a policy nobody re-read.**

`release/privacy-review.toml` records the review as data: `reviewed` (a full 40-character commit
SHA), `result` (what the reviewer concluded), and `paths` (the product directories the review
covered — `crates/decidr/src`, `crates/sc-agent-*/src`, `crates/sc-agent-py/python`,
`crates/sc-anthropic/src`, `crates/sc-llm/src`, `crates/sc-openai/src`, and the rest of the
request-and-storage path). `scripts/prerelease_tag.py` verifies the reviewed commit is an
ancestor of `HEAD`, then diffs `reviewed..HEAD` across those paths; any change fails the run
with `prerelease.privacy_review` and names the files. A `Cargo.toml` change that adds or drops
`sc-observability` also counts, because the policy describes what leaves the machine and a new
observability dependency changes that. A missing file, a short SHA, an empty `result` or an
empty `paths` list is an invalid review rather than a pass.

The second check is about publication, not review: if `docs/privacy` or `site/privacy` differs
from `origin/develop`, the tag fails with `prerelease.privacy_not_published`. The policy is
published from `develop`, so a policy edit still sitting on a release branch is not yet public.
Both checks run after the changelog checks and are reported together, in the same `{"ok": false,
"error": {"id": …, "message": …}}` JSON on stderr that the script already emitted, with exit 2.
`--dry-run` runs them too, so a doomed release fails before it writes anything. The procedure behind
it is written down in `docs/development/sc-publish.md`: ask ai-qa to review the product diff
against the policy alongside the changelog, record the SHA and rationale, and get Rand's approval
and a merge to `develop` for any policy change before tagging.

## Privacy reviewer or procurement contact

**As a privacy reviewer, I want a published policy that says exactly what decidr sends and stores, so that I can assess the tool without reverse-engineering its request path.** — niche

`decidr` now has a published policy at
[randlee.github.io/sc-agent/privacy/decidr/](https://randlee.github.io/sc-agent/privacy/decidr/),
rendered from `docs/privacy/decidr-privacy.md` and effective December 31, 2026 for version 0.6.4
and later. It names each default processor endpoint and credential variable — TypeSafe including
Jev, Anthropic, OpenAI, OpenRouter, Together, Nous, and the local Laya service — states that the
selected provider is the processor and may route onward to a model operated by another company,
and lists what a request can carry: decision text, structured state, questions and instructions,
the model identifier, a system prompt and an output schema. It also documents what stays on disk:
`sessions.sqlite3` under `SC_AGENT_HOME` or `~/.sc-agent`, always-on session recording with no
off switch for the public decision path, the separate diagnostic log with its 64 MiB rotation and
seven-day pruning, and the fact that `cache: false` disables cache reuse rather than recording.
The page exists so the winget manifest has a stable `PrivacyUrl` to point at
(winget-pkgs policy 1.5.1).

## Rust embedder using `sc-treesitter` — additive only

**As a Rust embedder, I want the new queries in `PREDEFINED`, so that `queries(language)` offers them without a second registry.** — niche

`PREDEFINED` gains four `(language, name, description, query)` rows; nothing is removed and no
signature moves. If you iterate it, note that C# `enums` now sits in alphabetical position among
the C# entries rather than first, so match on the language and name pair rather than an index.
The C# `structs` description still claims record structs, which is intentional.

## Python developer (decision API consumer) — no impact

`send`, `send_batch`, `Cancel`, `logger`, `log`, `flush`, `digest`, the `Run` class,
`sc_agent.decidr`, `sc_agent.sitr` and `sc_agent.judging` are untouched in this range. No
call-site changes, no schema changes, no reinstall ordering. Upgrading from 0.6.4 is a drop-in
wheel or package-manager bump.

---

## Compatibility and migration

- **Upgrading from 0.6.4:** additive. The new `sitr` queries appear in `sitr queries` output and
  are accepted as `sitr query` names; nothing else moves.
- **Upgrading from 0.6.0–0.6.3:** carry the v0.6.3 keychain fix with you — those three builds wait
  on an unanswered OS keychain prompt with no bound. 0.6.4 and 0.6.5 return
  `secrets.keyring_timeout` after 15 seconds.
- **Upgrading from 0.4.1:** apply the v0.6.0 migration notes — `models` rows, no top-level
  `timeout_secs`, no `laya` block, `provider=` replaced by model configuration.
- **Scripting the release pipeline:** `prerelease_tag.py` now needs `release/privacy-review.toml`
  and an up-to-date `origin/develop`; supply both or the tag fails with exit 2.
- **Python install name:** `pip install sc-decidr`; imports as `sc_agent`. Source builds need
  Rust; wheels for CPython 3.11+ ship for macOS, Linux and Windows in every release archive.

## About these persona sections

sc-agent still has no `user-stories.md` in the SC persona SSOT tree
(`~/github/hendrix/alpha-prime/sc-agent/`), so the sections above follow the audiences the
repository itself documents — `sitr` consumers, release engineers, privacy reviewers and Rust
embedders. That SSOT gap is tracked here rather than papered over, as in the v0.5.1, v0.6.0 and
v0.6.4 announcements.
