# Decision: Configuration has a shared scope and one scope per CLI, each global and per worktree

**Status:** Approved  
**Version:** 0.8.0  
**Created:** 2026-11-18  
**Last Updated:** 2026-12-04  
**Owner:** Rand Lee  
**Decision Date:** 2026-11-18  

---

## ADR-SAG-0020: Configuration has a shared scope and one scope per CLI, each global and per worktree

**Status:** Approved  

### Related Documents

**Requirements:**

- REQ-SAG-0013
- REQ-SAG-0019
- REQ-SAG-0020
- REQ-SAG-0021
- REQ-SAG-0135

**Architecture Decisions:**

- ADR-SAG-0021

### Context

sc-agent ships two CLIs today, `decidr` and `sitr`. CLI launchers for other agent harnesses, such as Claude Code, Codex CLI, Hermes and pi-agent, will be added as their peers. Apps such as plan-anchor and judge-jev wrap a CLI the way a named agent (`.claude/agents/<agent>.md`) wraps a harness. Agent-level settings, for agents such as `lai`, `sai`, `sanity`, `plan-anchor` and `judge-jev`, will later be provided by the CLI launchers.

Before this decision, every CLI read one shared file pair, `~/.sc-agent/default.json` and `~/.sc-agent/local.json`, with `SC_AGENT__<KEY>` environment overrides. That layout has no per-CLI settings and no per-repository layer: two worktrees of one repository cannot hold different settings, and a setting meant for one CLI applies to all of them.

Users write configuration in JSON, TOML or YAML, and sc-config 0.4.0 reads all three. Accepting several formats creates a new force: one folder can hold the same file in two formats.

sc-config 0.4.0 also defines `StandardLayers`, one layer order and one set of folders that sc products share. Building sc-agent's own file locations, merge rules and per-file checks beside it would duplicate sc-config and drift from the other sc products.

**Problem Statement:**

Each CLI needs its own settings, shared defaults may be overridden by a CLI file, and a repository or worktree must be able to override both, without sc-agent owning file handling that sc-config already provides.

### Decision

sc-agent adopts sc-config 0.4.0 `StandardLayers` as-is, with the family `sc-agent` and the products `sc-agent` then `<cli>` (owner ruling, Rand 4 Dec 2026, via arch-ai). Configuration has two kinds of scope and two locations.

- The shared scope is the file `sc-agent.json`, with its override `sc-agent.local.json`. It holds shared defaults for configuration-reading CLIs: the project/phase (ADR-SAG-0021), worker count, and optional local-runner settings. A CLI file may override those defaults.
- Each CLI that reads configuration has its own scope, the file `<cli>.json` named after the CLI, with its override `<cli>.local.json`: `decidr.json`, and the same pattern for every CLI added later. `sitr` reads no configuration.
- The user location is sc-config's user folder: the folder named by `SC_AGENT_HOME`, else `~/.sc-agent/`. An explicit configuration directory takes precedence.
- The project location is sc-config's project folder, `<worktree>/.sc-agent/`, where `<worktree>` is the root of the git work tree the CLI runs in. It holds the same file names with the same keys. Outside a git work tree there is no project location.

The CLIs and the files each one reads are these:

| CLI | User files | Project files | Environment prefix |
|---|---|---|---|
| `decidr` | `~/.sc-agent/decidr.local.json`, `~/.sc-agent/sc-agent.local.json`, `~/.sc-agent/decidr.json`, `~/.sc-agent/sc-agent.json` | `<worktree>/.sc-agent/decidr.local.json`, `<worktree>/.sc-agent/sc-agent.local.json`, `<worktree>/.sc-agent/decidr.json`, `<worktree>/.sc-agent/sc-agent.json` | `DECIDR_`, plus `SC_PROJECT` |
| `sitr` | none | none | none |

Every CLI has a row, and every cell is filled; a CLI that reads no file of a kind says `none`. The table is updated when a CLI is added.

A setting is looked up in the `StandardLayers` order, eleven layers, and the first layer that sets it wins:

1. the CLI flag;
2. the environment variable;
3. the project `<cli>.local.json`;
4. the project `sc-agent.local.json`;
5. the project `<cli>.json`;
6. the project `sc-agent.json`;
7. the user `<cli>.local.json`;
8. the user `sc-agent.local.json`;
9. the user `<cli>.json`;
10. the user `sc-agent.json`;
11. the built-in default.

sc-config merges objects key by key, so a higher layer's value for the same key wins and other keys pass through.

The `models` setting is a map keyed by model id, set only in configuration files, layers 3 to 10: each value is a structured row (REQ-SAG-0103) that a flag or flat environment variable cannot express. Its `short` field is the row's short name. Because it is a map, sc-config's merge lets a higher layer override one model's fields or add a model without restating the others.

What sc-config owns, sc-agent does not rebuild: file locations, stem probing, the merge, ambiguous-file and load errors, and ignoring a global-only setting (`proxy`, `providers.<name>.key`, `providers.<name>.base_url`) in a project file (REQ-SAG-0135). Secrets never come from configuration files. `<cli> doctor` prints what sc-config returns.

Environment variables are named after the CLI: `DECIDR_<SETTING>`, with the parts of a nested key joined by a double underscore (`DECIDR_LAYA__PORT`). A setting with a wider audience than sc-agent may have its own name; the project/phase is `SC_PROJECT` (ADR-SAG-0021).

Configuration files may be JSON, TOML or YAML, following sc-config 0.4.0 `StandardLayers` stem probing (owner ruling, Rand 3 Dec 2026). sc-config's `yaml` and `toml` features must be enabled: both are off by default, and without them the probe ignores YAML and TOML files. Each file name above, such as `decidr.json`, stands for its stem, `decidr`, with any of the extensions `.json`, `.yaml`, `.yml` and `.toml`. If none exists, the layer is absent. If exactly one exists, it is parsed by its extension. If more than one exists, loading fails with an error naming every path found; no file is silently picked.

**Key Principles:**

- A narrower location beats a wider one: project beats user.
- Within one location, a CLI's own file beats the shared file.
- sc-agent follows sc-config's standard locations, the same as every other sc product.

### Rationale

One file per CLI keeps each CLI's settings separate and lets a new CLI be added without touching another CLI's file. The shared file gives one place for shared defaults that a CLI file may override. The project location lets each worktree differ, which matters because worktrees of one repository often work on different phases at the same time. Env vars named after the CLI keep one CLI's override from reaching another. Adopting `StandardLayers` as-is keeps sc-agent's layering identical to the other sc products and leaves file handling in one crate.

Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.

### Consequences

**Positive:**

- A CLI added later gets its own global and local file without a schema change to any other file.
- A worktree can override any setting without editing the user's global files.
- Users may write configuration in the format they already use.
- A project file can override one model's fields or add a model without restating the model list.
- sc-agent carries no file-handling code of its own.

**Negative:**

- A setting can now come from eleven places; `decidr doctor` reports a `path | value | source` table.
- Existing project files under `<worktree>/.sc/sc-agent/` are no longer read until moved to `<worktree>/.sc-agent/`, and an existing `models` array no longer loads.
- A model id can hold only one row, so one model id served by two providers cannot be configured as two rows.
- Behaviour sc-config lacks, such as ignoring a global-only setting in a project file, waits on an sc-config release.
- A folder holding one file in two formats fails to load until the user removes one; a test must cover each of the four extensions.

### Alternatives Considered

#### Alternative 1: Keep one shared file pair with a section per CLI

**Description:**

Keep `default.json` and `local.json` and give each CLI a section inside them.

**Pros:**

- One file to edit.

**Cons:**

- Every CLI's schema lives in one file, and adding a CLI changes it.
- `local.json` is a per-machine file in the same folder, not a repository layer.

**Why Rejected:**

It has no per-repository layer, and every CLI would share one file.

#### Alternative 2: Project files at `<worktree>/.sc/sc-agent/`

**Description:**

Keep sc-agent's project folder under `.sc/`, by inserting a custom file layer instead of sc-config's project slot.

**Pros:**

- sc files in a repository share one `.sc/` folder and one `.gitignore` entry.

**Cons:**

- sc-agent would own its own file layer and differ from every other sc product.

**Why Rejected:**

The owner ruled that file handling is sc-config's concern; sc-agent uses sc-config's standard location (Rand 4 Dec 2026, via arch-ai).

#### Alternative 3: JSON only

**Description:**

Read only `.json` files.

**Pros:**

- No rule is needed for two formats of one file.

**Cons:**

- Users who keep configuration in TOML or YAML must convert it.

**Why Rejected:**

sc-config 0.4.0 reads all three formats and its stem probing already refuses conflicting files, so restricting to JSON costs users and saves nothing.

#### Alternative 4: Pick one file by format precedence when several exist

**Description:**

When two formats of one file exist, read the first in a fixed order such as JSON, YAML, TOML.

**Pros:**

- A folder with two formats still loads.

**Cons:**

- A setting in the file not picked is silently ignored.

**Why Rejected:**

A silent choice hides a user's setting; sc-config fails with an error naming both paths instead.

#### Alternative 5: Keep `models` as an array

**Description:**

Keep `models` as an array of rows, each naming its model id.

**Pros:**

- One model id can appear in several rows, one per provider.

**Cons:**

- sc-config's merge replaces an array whole, so a project file cannot add or change one model without restating them all, or sc-agent must merge arrays itself.

**Why Rejected:**

A map keyed by model id merges with sc-config's normal layered merge and needs no per-file handling in sc-agent.
