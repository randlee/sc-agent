# Decision: Configuration has a shared scope and one scope per CLI, each global and per worktree

**Status:** Approved  
**Version:** 0.7.1  
**Created:** 2026-11-18  
**Last Updated:** 2026-12-25  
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

**Architecture Decisions:**

- ADR-SAG-0021

### Context

sc-agent ships two CLIs today, `decidr` and `sitr`. CLI launchers for other agent harnesses, such as Claude Code, Codex CLI, Hermes and pi-agent, will be added as their peers. Apps such as plan-anchor and judge-jev wrap a CLI the way a named agent (`.claude/agents/<agent>.md`) wraps a harness. Agent-level settings, for agents such as `lai`, `sai`, `sanity`, `plan-anchor` and `judge-jev`, will later be provided by the CLI launchers.

Before this decision, every CLI read one shared file pair, `~/.sc-agent/default.json` and `~/.sc-agent/local.json`, with `SC_AGENT__<KEY>` environment overrides. That layout has no per-CLI settings and no per-repository layer: two worktrees of one repository cannot hold different settings, and a setting meant for one CLI applies to all of them.

Users write configuration in JSON, TOML or YAML, and sc-config 0.4.0 reads all three. Accepting several formats creates a new force: one folder can hold the same file in two formats.

**Problem Statement:**

Each CLI needs its own settings, shared defaults may be overridden by a CLI file, and a repository or worktree must be able to override both.

### Decision

Configuration has two kinds of scope and two locations.

- The shared scope is the file `sc-agent.json`. It holds shared defaults for configuration-reading CLIs: the project/phase (ADR-SAG-0021), worker count, and optional local-runner settings. A CLI file may override those defaults.
- Each CLI that reads configuration has its own scope, the file `<cli>.json` named after the CLI: `decidr.json`, and the same pattern for every CLI added later. `sitr` reads no configuration.
- The global location is `~/.sc-agent/`, the user's home directory joined with `.sc-agent` on every platform, or the folder named by nonempty `SC_AGENT_HOME`. An explicit configuration directory takes precedence for configuration files. It does not move the session database (ADR-SAG-0023).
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

Model entries, the objects of the `models` array, are set only in configuration files, layers 3 to 8: each is a structured row (REQ-SAG-0103) that a flag or flat environment variable cannot express. Its `short` field is the row's short name.

Environment variables are named after the CLI: `DECIDR_<SETTING>`, with the parts of a nested key joined by a double underscore (`DECIDR_LAYA__PORT`). A setting with a wider audience than sc-agent may have its own name; the project/phase is `SC_PROJECT` (ADR-SAG-0021).

Configuration files may be JSON, TOML or YAML, following sc-config 0.4.0 `StandardLayers` stem probing (owner ruling, Rand 3 Dec 2026). sc-config's `yaml` and `toml` features must be enabled: both are off by default, and without them the probe ignores YAML and TOML files. Each file name above, such as `decidr.json`, stands for its stem, `decidr`, with any of the extensions `.json`, `.yaml`, `.yml` and `.toml`. If none exists, the layer is absent. If exactly one exists, it is parsed by its extension. If more than one exists, loading fails with an error naming every path found; no file is silently picked.

**Key Principles:**

- A narrower location beats a wider one: local beats global.
- Within one location, a CLI's own file beats the shared file.
- sc ecosystem files in a repository live under `.sc/`, so a repository needs one `.gitignore` entry rather than one per tool.

### Rationale

One file per CLI keeps each CLI's settings separate and lets a new CLI be added without touching another CLI's file. The shared file gives one place for shared defaults that a CLI file may override. The local location under `.sc/` lets each worktree differ, which matters because worktrees of one repository often work on different phases at the same time. Env vars named after the CLI keep one CLI's override from reaching another.

Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.

### Consequences

**Positive:**

- A CLI added later gets its own global and local file without a schema change to any other file.
- A worktree can override any setting without editing the user's global files.
- Users may write configuration in the format they already use.

**Negative:**

- A setting can now come from nine places; `decidr doctor` reports a `path | value | source` table.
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

#### Alternative 2: Local files at `<worktree>/.sc-agent/`

**Description:**

Mirror the global folder name at the worktree root.

**Pros:**

- The same folder name in both locations.

**Cons:**

- Each sc tool would add its own dot folder at the repository root.

**Why Rejected:**

sc ecosystem files are consolidated under `.sc/`.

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
