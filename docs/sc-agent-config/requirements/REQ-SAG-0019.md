# Requirement: Configuration file locations and lookup order

**Status:** Approved  
**Version:** 0.12.0  
**Created:** 2026-11-18  
**Last Updated:** 2026-12-04  
**Owner:** Rand Lee  

---

## REQ-SAG-0019: Configuration file locations and lookup order

**Status:** Approved  

### Requirement Statement

Definitions: A CLI is an sc-agent command-line program that reads configuration, such as `decidr`; `<cli>` is its program name. `sitr` reads no configuration. A file stem is `sc-agent`, `sc-agent.local`, `<cli>` or `<cli>.local`, the name without its extension of a configuration file that `<cli>` loads. The candidate files for a file stem are `<stem>.json`, `<stem>.yaml`, `<stem>.yml` and `<stem>.toml` in one folder. The shared file is the candidate file that exists for the file stem `sc-agent` or `sc-agent.local`, such as `sc-agent.json`. A CLI file is the candidate file that exists for the file stem `<cli>` or `<cli>.local`, such as `<cli>.json`. A layer's file is the candidate file that exists for its file stem; when none exists, the layer is absent. The user folder is sc-config's user folder for the family `sc-agent`: the folder named by `SC_AGENT_HOME` when that variable is set and non-empty, else `~/.sc-agent/`. An explicit `--config-dir` (or wheel `config_dir`) takes precedence over that variable. `<worktree>` is the root of the git work tree containing the folder the CLI runs in. The project folder is `<worktree>/.sc-agent/`, sc-config's project folder for the family `sc-agent`. A layer is one source of a setting's value. The layer order is sc-config 0.4.0 `StandardLayers` order for the family `sc-agent` and the products `sc-agent` then `<cli>`, highest first: the CLI flag; the environment variable; in the project folder `<cli>.local`, `sc-agent.local`, `<cli>`, `sc-agent`; in the user folder `<cli>.local`, `sc-agent.local`, `<cli>`, `sc-agent`; the built-in default. The project-folder layers are the four layers whose files are in the project folder. A typed error is an error value (REQ-SAG-0016). The key path is the dotted path of a configuration key within its file, such as `laya.port`. The shared settings are the defaults for configuration-reading CLIs that the shared file, such as `sc-agent.json`, holds. A model request is a request that asks a model for a reply, as `decidr send` does. The settings table is the list of rows sc-config returns for the resolved configuration, one per setting, with the columns `path`, `value` and `source`; a declared setting that no layer sets keeps its row, with the source `unset`. The source of a value is the layer it comes from, shown with sc-config's labels: `flags`, the environment variable name, the file path or `defaults`. A declared setting is a setting that a CLI accepts; each field of a provider row counts as declared. A secret value is a credential, the userinfo part of a URL, or the value of a setting that is not declared. A missing-setting error is a typed error that names the setting and every layer that can set it. A local endpoint is a keyless provider that runs a local model, such as laya and decider; its address is its host and port. The `models` setting is a map keyed by model id; sc-config merges it key by key across layers, and a higher layer's value for the same model id wins. A model entry is one key and its value in the resolved `models` map; its key is the row's model id, its `short` field is the row's short name and its `provider` field is the row's provider. The `released` field is the model release date. A resolved model entry requires `short` and `provider`. A model entry whose model id matches a built-in row replaces that row.

**MUST statements:**

- When a required setting has no built-in default and no layer sets it, the CLI MUST return a missing-setting error.
- Each configuration file MUST accept the shared settings.
- A CLI file MUST accept that CLI's settings.
- An unknown key in a configuration file MUST cause a typed load error.
- A CLI MUST take each setting's value from the first layer in the layer order that sets it.
- The `cache` setting MUST default to `true`.
- A model entry MUST add one row to the model table.
- When a model entry supplies `released`, its value MUST be a date in `YYYY-MM-DD` format.
- A local endpoint's address MUST be settable in configuration.
- When the CLI does not run inside a git work tree, it MUST skip the project-folder layers.
- Each CLI's `<cli> doctor` command, such as `decidr doctor`, MUST report the settings table.
- In each row of the settings table, the `source` cell MUST show the source of that row's value.

**MUST NOT statements:**

- A model entry MUST NOT set `released` to null.
- A CLI MUST NOT read another CLI's CLI file, such as its `<cli>.json`.
- While it loads configuration, a CLI MUST NOT write to any configuration file.
- `<cli> doctor` MUST NOT send a model request.
- `<cli> doctor` MUST NOT write a file.
- `<cli> doctor` MUST NOT print a secret value.

### Rationale

One file per CLI lets a CLI be added without changing another CLI's file. The shared file holds shared defaults that a CLI file may override. The project folder lets worktrees of one repository hold different settings, such as different phases. A settable local endpoint host lets a local model run on another computer. Configuration files may be JSON, TOML or YAML, following sc-config 0.4.0 `StandardLayers` stem probing (owner ruling, Rand 3 Dec 2026). Owner ruling, Rand 4 Dec 2026, via arch-ai: file locations, stem probing, layered merge, ambiguous-file errors, load-error locations and ignoring global-only settings in project files (REQ-SAG-0135) are sc-config's concerns, so this record states only what sc-agent does; sc-agent adopts `StandardLayers` as-is, moves its project folder from `<worktree>/.sc/sc-agent/` to sc-config's `<worktree>/.sc-agent/`, and `<cli> doctor` prints what sc-config returns, redacted as REQ-SAG-0019 requires. An override with a different value may later be logged by sc-config as a sign of wrong data in one layer. Configuration may add model rows because built-in rows go stale. Model entries form one map keyed by model id, so a project file can override or add one model without restating the others; model selection then compares every row for a short name by release date and by whether its provider needs a key (REQ-SAG-0102, REQ-SAG-0103).

Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.

### Success Criteria

**Acceptance Criteria:**

- [ ] CLI run (`decidr doctor`): with `SC_AGENT_HOME` set to a folder holding `decidr.json` with `workers` set, decidr uses that `workers` value and doctor reports `$SC_AGENT_HOME/decidr.json` as its source; an explicit configuration directory overrides it.
- [ ] CLI run (`decidr doctor`): with `workers` set to 4 in the user-folder `decidr.json` and 2 in the project-folder `decidr.json`, decidr uses 2 and reports the project-folder `decidr.json` as its source.
- [ ] Unit test (shared settings): with `project` set only in the user-folder `sc-agent.json`, decidr uses it.
- [ ] Unit test (missing setting): with a required setting set in no layer, the load fails with a missing-setting error.
- [ ] Unit test (CLI file): a `decidr` setting in `decidr.local.json` is accepted.
- [ ] Unit test (formats): a `workers` setting in a project-folder CLI file named `decidr.toml`, then `decidr.yaml`, then `decidr.yml`, each sets `workers`.
- [ ] Unit test (layer order): with `workers` set to 2 in the project-folder `sc-agent.local.json` and 3 in the project-folder `decidr.json`, decidr uses 2.
- [ ] Unit test (unknown key): an unknown key in the project-folder `decidr.json` fails the load with a typed error naming that file and key path.
- [ ] Unit test (work tree): outside a git work tree, a `.sc-agent/decidr.json` in the current folder is not read as a project-folder file.
- [ ] CLI run (`decidr doctor`): with `"project": "phase-a"` in `<worktree>/.sc-agent/decidr.json`, `decidr doctor` reports the row `project | phase-a | <worktree>/.sc-agent/decidr.json`.
- [ ] CLI run (`decidr doctor`): with `"project": "phase-a"` only in the project-folder `sc-agent.json`, `decidr doctor` reports the `project` row with that file as its source.
- [ ] Unit test (other CLI): a key in a `sitr.json` beside `decidr.json` does not reach decidr's settings.
- [ ] Unit test (no write): loading configuration leaves every configuration file's bytes and modification time unchanged.
- [ ] Unit test (doctor offline): `decidr doctor` run through its Rust entry point with a provider stub that fails on any request completes without calling the stub.
- [ ] Unit test (doctor no write): `decidr doctor` run in an empty temporary home and work tree leaves both directory listings unchanged.
- [ ] Unit test (model entry): with `"models": {"openai/gpt-6.1-luna": {"short": "luna", "provider": "nous", "released": "2026-11-20"}}` in the user-folder `sc-agent.json`, the model table has a `luna` row with id `openai/gpt-6.1-luna` and provider `nous`.
- [ ] Unit test (model merge): with the `luna` entry above in the user-folder `sc-agent.json` and `"models": {"openai/gpt-6.1-luna": {"provider": "openrouter"}}` in the project-folder `sc-agent.json`, the `luna` row's provider is `openrouter`, and a second model id in the project file adds a second row.
- [ ] Unit test (model release): a model entry with `released` set to `2026-11-20` loads; an invalid date or null fails the load.
- [ ] Unit test (local endpoint): with `laya.host` set to another computer's address in the user-folder `sc-agent.json`, the resolved laya endpoint uses that host.
- [ ] CLI run (`decidr doctor`): with `DECIDR_API_KEY=sk-test`, `proxy` set to `http://u:p@h:8080`, and an undeclared key `extra: "x"` in the user-folder `decidr.json`, the output contains none of `sk-test`, `u:p` and `"x"`, and the `workers` row still prints its value.
- [ ] Unit test (cache default): with no `cache` set in any layer, the resolved `cache` setting is `true`.

### Dependencies

**Related:**

- REQ-SAG-0013
- REQ-SAG-0016
- REQ-SAG-0020
- REQ-SAG-0021
- REQ-SAG-0135
- ADR-SAG-0020
