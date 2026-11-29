# Wave 4 approved changes and record diffs

Panels 1–9 approved. This includes all changed records and actual diffs; non-statement fields require manual independent review.

## REQ-SAG-0009 — docs/requirements/REQ-SAG-0009.md

Panel 4:

```json
{
  "record": "REQ-SAG-0009",
  "before": "The low-level crates are `sc-agent` and `sc-treesitter`.",
  "after": "The low-level crates are the layer-1 crates (ADR-SAG-0004) and `sc-treesitter`.",
  "reword_justification": "The old sc-agent crate is removed; ADR-SAG-0004 and the phase-m layer-1 boundary name its successors."
}
```

Actual before → after diff (base f13025de):

```diff
diff --git a/docs/requirements/REQ-SAG-0009.md b/docs/requirements/REQ-SAG-0009.md
index 7cc26601..7c5af45a 100644
--- a/docs/requirements/REQ-SAG-0009.md
+++ b/docs/requirements/REQ-SAG-0009.md
@@ -14,7 +14,7 @@
 
 ### Requirement Statement
 
-Definitions: tokio is the Rust async runtime. The low-level crates are `sc-agent` and `sc-treesitter`.
+Definitions: tokio is the Rust async runtime. The low-level crates are the layer-1 crates (ADR-SAG-0004) and `sc-treesitter`.
 
 **MUST statements:**
 
```

## ADR-SAG-0020 — docs/sc-agent-config/adr/ADR-SAG-0020.md

Panel 5:

```json
{
  "record": "ADR-SAG-0020",
  "before": "Configuration has two kinds of scope and two locations.\n\n- The shared scope is the file `sc-agent.json`. It holds shared defaults for configuration-reading CLIs: the project/phase (ADR-SAG-0021), worker count, and optional local-runner settings. A CLI file may override those defaults.\n- Each CLI that reads configuration has its own scope, the file `<cli>.json` named after the CLI: `decidr.json`, and the same pattern for every CLI added later. `sitr` reads no configuration.\n- The global location is `~/.sc-agent/`, the user's home directory joined with `.sc-agent` on every platform, or the folder named by nonempty `SC_AGENT_HOME`. An explicit configuration directory takes precedence.\n- The local location is `<worktree>/.sc/sc-agent/`, where `<worktree>` is the root of the git work tree the CLI runs in. It holds the same file names with the same keys.\n\nThe CLIs and the files each one reads are these:\n\n| CLI | Global files | Local files | Environment prefix |\n|---|---|---|---|\n| `decidr` | `~/.sc-agent/decidr.local.json`, `~/.sc-agent/decidr.json`, `~/.sc-agent/sc-agent.json` | `<worktree>/.sc/sc-agent/decidr.local.json`, `<worktree>/.sc/sc-agent/decidr.json`, `<worktree>/.sc/sc-agent/sc-agent.json` | `DECIDR_`, plus `SC_PROJECT` |\n| `sitr` | none | none | none |\n\nEvery CLI has a row, and every cell is filled; a CLI that reads no file of a kind says `none`. The table is updated when a CLI is added.\n\nA setting is looked up in nine layers, and the first layer that sets it wins:\n\n1. the CLI flag;\n2. the environment variable;\n3. the local `<cli>.local.json`;\n4. the local `<cli>.json`;\n5. the local `sc-agent.json`;\n6. the global `<cli>.local.json`;\n7. the global `<cli>.json`;\n8. the global `sc-agent.json`;\n9. the built-in default.\n\nModel entries, `models.<alias>`, are set only in configuration files, layers 3 to 8: each is a structured row (REQ-SAG-0103) that a flag or flat environment variable cannot express. `<alias>` becomes the row's short name. A row's provider is one sc-agent already has.\n\nEnvironment variables are named after the CLI: `DECIDR_<SETTING>`, with the parts of a nested key joined by a double underscore (`DECIDR_LAYA__PORT`). A setting with a wider audience than sc-agent may have its own name; the project/phase is `SC_PROJECT` (ADR-SAG-0021).\n\nConfiguration files are JSON.",
  "after": "Configuration has two kinds of scope and two locations.\n\n- The shared scope is the file `sc-agent.json`. It holds shared defaults for configuration-reading CLIs: the project/phase (ADR-SAG-0021), worker count, and optional local-runner settings. A CLI file may override those defaults.\n- Each CLI that reads configuration has its own scope, the file `<cli>.json` named after the CLI: `decidr.json`, and the same pattern for every CLI added later. `sitr` reads no configuration.\n- The global location is `~/.sc-agent/`, the user's home directory joined with `.sc-agent` on every platform, or the folder named by nonempty `SC_AGENT_HOME`. An explicit configuration directory takes precedence.\n- The local location is `<worktree>/.sc/sc-agent/`, where `<worktree>` is the root of the git work tree the CLI runs in. It holds the same file names with the same keys.\n\nThe CLIs and the files each one reads are these:\n\n| CLI | Global files | Local files | Environment prefix |\n|---|---|---|---|\n| `decidr` | `~/.sc-agent/decidr.local.json`, `~/.sc-agent/decidr.json`, `~/.sc-agent/sc-agent.json` | `<worktree>/.sc/sc-agent/decidr.local.json`, `<worktree>/.sc/sc-agent/decidr.json`, `<worktree>/.sc/sc-agent/sc-agent.json` | `DECIDR_`, plus `SC_PROJECT` |\n| `sitr` | none | none | none |\n\nEvery CLI has a row, and every cell is filled; a CLI that reads no file of a kind says `none`. The table is updated when a CLI is added.\n\nA setting is looked up in nine layers, and the first layer that sets it wins:\n\n1. the CLI flag;\n2. the environment variable;\n3. the local `<cli>.local.json`;\n4. the local `<cli>.json`;\n5. the local `sc-agent.json`;\n6. the global `<cli>.local.json`;\n7. the global `<cli>.json`;\n8. the global `sc-agent.json`;\n9. the built-in default.\n\nModel entries, `models.<alias>`, are set only in configuration files, layers 3 to 8: each is a structured row (REQ-SAG-0103) that a flag or flat environment variable cannot express. `<alias>` becomes the row's short name.\n\nEnvironment variables are named after the CLI: `DECIDR_<SETTING>`, with the parts of a nested key joined by a double underscore (`DECIDR_LAYA__PORT`). A setting with a wider audience than sc-agent may have its own name; the project/phase is `SC_PROJECT` (ADR-SAG-0021).\n\nConfiguration files are JSON.",
  "reword_justification": "Deleting the extra provider restriction preserves the rest of the single ADR decision block."
}
```

Actual before → after diff (base f13025de):

```diff
diff --git a/docs/sc-agent-config/adr/ADR-SAG-0020.md b/docs/sc-agent-config/adr/ADR-SAG-0020.md
index 40afcb5a..66d96465 100644
--- a/docs/sc-agent-config/adr/ADR-SAG-0020.md
+++ b/docs/sc-agent-config/adr/ADR-SAG-0020.md
@@ -66,7 +66,7 @@ A setting is looked up in nine layers, and the first layer that sets it wins:
 8. the global `sc-agent.json`;
 9. the built-in default.
 
-Model entries, `models.<alias>`, are set only in configuration files, layers 3 to 8: each is a structured row (REQ-SAG-0103) that a flag or flat environment variable cannot express. `<alias>` becomes the row's short name. A row's provider is one sc-agent already has.
+Model entries, `models.<alias>`, are set only in configuration files, layers 3 to 8: each is a structured row (REQ-SAG-0103) that a flag or flat environment variable cannot express. `<alias>` becomes the row's short name.
 
 Environment variables are named after the CLI: `DECIDR_<SETTING>`, with the parts of a nested key joined by a double underscore (`DECIDR_LAYA__PORT`). A setting with a wider audience than sc-agent may have its own name; the project/phase is `SC_PROJECT` (ADR-SAG-0021).
 
```

## REQ-SAG-0801 — docs/sc-agent-config/requirements/REQ-SAG-0801.md

Panel 9:

```json
{
  "record": "REQ-SAG-0801",
  "before": "The 4b decider model is the `decider-4b-v2.1` row."
}
```

Panel 9:

```json
{
  "record": "REQ-SAG-0801",
  "before": "A unit test resolves `decider` to the 4b decider row."
}
```

Panel 9:

```json
{
  "record": "REQ-SAG-0801",
  "before": "A search of the whole workspace, outside tests, finds no host or port literal for a local runner."
}
```

Actual before → after diff (base f13025de):

```diff
diff --git a/docs/sc-agent-config/requirements/REQ-SAG-0801.md b/docs/sc-agent-config/requirements/REQ-SAG-0801.md
index d12ff307..7a425d00 100644
--- a/docs/sc-agent-config/requirements/REQ-SAG-0801.md
+++ b/docs/sc-agent-config/requirements/REQ-SAG-0801.md
@@ -14,7 +14,7 @@
 
 ### Requirement Statement
 
-Definitions: The Jev API is the request and reply format of TypeSafe's Jev decision service (ADR-SAG-0001). A local decision runner is a daemon on the user's machine or network that serves a decision model through the Jev API. sc-agent has two, `laya` and `decider`. A runner's network address is its host and port. A decision model is a model that `sc-agent` can send a decision request to. The 4b decider model is the `decider-4b-v2.1` row. A local model is a model-table row whose model is served by a local decision runner. A paid API is a provider that needs an API key; its key is sent only to the provider's built-in endpoint.
+Definitions: The Jev API is the request and reply format of TypeSafe's Jev decision service (ADR-SAG-0001). A local decision runner is a daemon on the user's machine or network that serves a decision model through the Jev API. sc-agent has two, `laya` and `decider`. A runner's network address is its host and port. A decision model is a model that `sc-agent` can send a decision request to.  A local model is a model-table row whose model is served by a local decision runner. A paid API is a provider that needs an API key; its key is sent only to the provider's built-in endpoint.
 
 **MUST statements:**
 
@@ -36,11 +36,9 @@ Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.
 
 - [ ] A unit test sets `laya.host` and `laya.port` in configuration and checks the request goes to them with no rebuild.
 - [ ] A unit test finds a fixed model id in the model-table row of every local decision runner model.
-- [ ] A unit test resolves `decider` to the 4b decider row.
 - [ ] A CLI run of each command that selects a decision model accepts `--model laya` and `--model decider`.
 - [ ] A unit test with a stub local runner checks that the request it receives is in the Jev API format.
 - [ ] A unit test sends to a local model row added in configuration with another computer's host and checks the request reaches that host.
-- [ ] A search of the whole workspace, outside tests, finds no host or port literal for a local runner.
 - [ ] A unit test with configuration naming another endpoint for a paid provider checks that the provider's key is still sent only to its built-in endpoint.
 
 ### Dependencies
```

## ADR-SAG-0019 — docs/sc-agent-py/adr/ADR-SAG-0019.md

Panel 8:

```json
{
  "record": "ADR-SAG-0019",
  "before": "The wheel is the one consumer boundary. Decision numbers are stable; there is no decision 3.\n\n1. **The wheel is the consumer boundary.** Every consumer concern except prompt authoring and result interpretation belongs in sc-decidr: model selection, API keys (environment, repo-root `.env`, OS keyring), session logging, the general Logger, errors with a stored category (decisions 2, 5 and 6), limits and cancellation (decisions 7 and 14) and position-tagged batch results (decision 8). Session logging is always on, tagged with `project` and `agent_role`, written by sc-agent's session sink (ADR-SAG-0021). All Jev queries and responses therefore take one path.\n\n   **The integration artifact is a generated module** (REQ-SAG-0018), rendered by each consumer from the sc-compose template `sc_agent/templates/consumer.py.j2`; the wheel moves to maturin's mixed layout and `import sc_agent` is unchanged.\n\n   - The template covers the decision call, model pass-through, logging wiring, cancellation and the error-to-category-to-code mapping.\n   - model selectors are Run arguments.\n   - A result line holds only the generic result fields; session data stays in the session row. The module reads session rows only through `sc_agent.session_rows`.\n   - Python results are typed values, not dicts.\n   - sc-compose is an external render tool, not a wheel dependency; the template's front matter declares its sc-compose minimum (`requires.cli`), declared, not enforced.\n\n   **The lower-level API stays the contract.** `Run` (with `send` and `send_batch`), `session_rows`, `provider_keys`, `TYPESAFE`, `digest`, `logger`, `log`, `flush` and `sc_agent.sitr` are public, and the generated code uses only them and the standard library.\n\n2. **Typed fields: `attempts` and `category`.** An error value carries at least `id`, `message` and `action`, plus `attempts` (sends made, the first included) and `category` (decision 6) when they apply; unset fields are not written (REQ-SAG-0016).\n\n5. **Python errors.** (REQ-SAG-0002, REQ-SAG-0016).\n\n6. **The category is stored when the error is built.** The categories are `busy`, `quota`, `auth`, `network`, `response_invalid`, `validation`, `cancelled`, `config`, `log` and `other`. Every error stores its category, which Python reads from the `category` field (REQ-SAG-0017). Retryable means worth resubmitting as a new call later, after the wheel's own resends have run out; it is true for `busy` and `network` only, and a consumer that resubmits waits first rather than wrapping the wheel in an immediate retry loop.\n\n7. **Per-run limits: `timeout_secs` and `workers`.** A Run takes an optional timeout and worker count, for that Run's calls only (`--timeout-secs` and `--workers` on the CLI); `None` means the configured value, and every send, resends included, gets the full timeout. The timeout defaults to 120 s; REQ-SAG-0702 holds the rules.\n\n8. **`send_batch` returns one result per request, each with its input position**, while `on_result` still receives each line as it finishes (REQ-SAG-0702).\n\n11. **sitr is an optional, separate section of the consumer template.** It uses `sc_agent.sitr` only (ADR-SAG-0005, ADR-SAG-0021) and is kept separate from the decision call: extraction runs outside the decision path, and its output feeds the consumer's prompt authoring. In this phase one offline test shows extraction output reaching a dry-run request.\n\n14. **A run is a context object.** `sc_agent.Run(tool=, tool_version=, cache=, ...)` is created once per tool command and closed when its calls are done (`with sc_agent.Run(...) as run:`); creating it mints the run's ULID `run_id` in Rust (as are `session_id` ULIDs), readable as `run.run_id`.",
  "after": "The wheel is the one consumer boundary. Decision numbers are stable; there is no decision 3.\n\n1. **The wheel is the consumer boundary.** Every consumer concern except prompt authoring and result interpretation belongs in sc-decidr: model selection, API keys (environment, repo-root `.env`, OS keyring), session logging, the general Logger, errors with a stored category (decisions 2, 5 and 6), limits and cancellation (decisions 7 and 14) and position-tagged batch results (decision 8). Session logging is always on, tagged with `project` and `agent_role`, written by sc-agent's session sink (ADR-SAG-0021). All Jev queries and responses therefore take one path.\n\n   **The integration artifact is a generated module** (REQ-SAG-0018), rendered by each consumer from the sc-compose template `sc_agent/templates/consumer.py.j2`; the wheel moves to maturin's mixed layout and `import sc_agent` is unchanged.\n\n   - The template covers the decision call, model pass-through, logging wiring, cancellation and the error-to-category-to-code mapping.\n   - model selectors are Run arguments.\n   - A result line holds only the generic result fields; session data stays in the session row. The module reads session rows only through `sc_agent.session_rows`.\n   - Python results are typed values, not dicts.\n   - sc-compose is an external render tool, not a wheel dependency; the template's front matter declares its sc-compose minimum (`requires.cli`), declared, not enforced.\n\n   **The lower-level API stays the contract.** `Run` (with `send` and `send_batch`), `session_rows`, `provider_keys`, `TYPESAFE`, `digest`, `logger`, `log`, `flush` and `sc_agent.sitr` are public, and the generated code uses only them and the standard library.\n\n2. **Typed fields: `attempts` and `category`.** An error value carries at least `id`, `message` and `action`, plus `attempts` (sends made, the first included) and `category` (decision 6) when they apply; unset fields are not written (REQ-SAG-0016).\n\n5. **Python errors.** (REQ-SAG-0002, REQ-SAG-0016).\n\n6. **The category is stored when the error is built.** The categories are `busy`, `quota`, `auth`, `network`, `response_invalid`, `validation`, `cancelled`, `config`, `log` and `other`. Every error stores its category, which Python reads from the `category` field (REQ-SAG-0017). Retryable means worth resubmitting as a new call later, after the wheel's own resends have run out; it is true for `busy` and `network` only, and a consumer that resubmits waits first rather than wrapping the wheel in an immediate retry loop.\n\n7. **Per-run limits: `timeout_secs` and `workers`.** A Run takes an optional timeout and worker count, for that Run's calls only (`--timeout-secs` and `--workers` on the CLI); `None` means the configured value, and every send, resends included, gets the full timeout. REQ-SAG-0702 holds the rules.\n\n8. **`send_batch` returns one result per request, each with its input position**, while `on_result` still receives each line as it finishes (REQ-SAG-0702).\n\n11. **sitr is an optional, separate section of the consumer template.** It uses `sc_agent.sitr` only (ADR-SAG-0005, ADR-SAG-0021) and is kept separate from the decision call: extraction runs outside the decision path, and its output feeds the consumer's prompt authoring. In this phase one offline test shows extraction output reaching a dry-run request.\n\n14. **A run is a context object.** `sc_agent.Run(tool=, tool_version=, cache=, ...)` is created once per tool command and closed when its calls are done (`with sc_agent.Run(...) as run:`); creating it mints the run's ULID `run_id` in Rust (as are `session_id` ULIDs), readable as `run.run_id`.",
  "reword_justification": "Delete only the fixed default clause within the single decision block; retain the link to REQ-SAG-0702."
}
```

Actual before → after diff (base f13025de):

```diff
diff --git a/docs/sc-agent-py/adr/ADR-SAG-0019.md b/docs/sc-agent-py/adr/ADR-SAG-0019.md
index 784d083d..90cc9716 100644
--- a/docs/sc-agent-py/adr/ADR-SAG-0019.md
+++ b/docs/sc-agent-py/adr/ADR-SAG-0019.md
@@ -68,7 +68,7 @@ The wheel is the one consumer boundary. Decision numbers are stable; there is no
 
 6. **The category is stored when the error is built.** The categories are `busy`, `quota`, `auth`, `network`, `response_invalid`, `validation`, `cancelled`, `config`, `log` and `other`. Every error stores its category, which Python reads from the `category` field (REQ-SAG-0017). Retryable means worth resubmitting as a new call later, after the wheel's own resends have run out; it is true for `busy` and `network` only, and a consumer that resubmits waits first rather than wrapping the wheel in an immediate retry loop.
 
-7. **Per-run limits: `timeout_secs` and `workers`.** A Run takes an optional timeout and worker count, for that Run's calls only (`--timeout-secs` and `--workers` on the CLI); `None` means the configured value, and every send, resends included, gets the full timeout. The timeout defaults to 120 s; REQ-SAG-0702 holds the rules.
+7. **Per-run limits: `timeout_secs` and `workers`.** A Run takes an optional timeout and worker count, for that Run's calls only (`--timeout-secs` and `--workers` on the CLI); `None` means the configured value, and every send, resends included, gets the full timeout. REQ-SAG-0702 holds the rules.
 
 8. **`send_batch` returns one result per request, each with its input position**, while `on_result` still receives each line as it finishes (REQ-SAG-0702).
 
```

## REQ-SAG-0201 — docs/sc-agent-schema/requirements/REQ-SAG-0201.md

Panel 2:

```json
{
  "record": "REQ-SAG-0201",
  "before": "`sc-agent` MUST define every type that maps to the Jev API.",
  "after": "`sc-agent-schema` MUST define every type that maps to the Jev API.",
  "reword_justification": "The old sc-agent crate is removed; ADR-SAG-0004 and the phase-m layer-1 boundary name its successors."
}
```

Panel 2:

```json
{
  "record": "REQ-SAG-0201",
  "before": "`sc-agent` MUST cover 100% of the Jev API request and response.",
  "after": "`sc-agent-schema` MUST cover 100% of the Jev API request and response.",
  "reword_justification": "The old sc-agent crate is removed; ADR-SAG-0004 and the phase-m layer-1 boundary name its successors."
}
```

Panel 2:

```json
{
  "record": "REQ-SAG-0201",
  "before": "Unit tests verify that each request and response example in the TypeSafe API documentation (https://docs.typesafe.ai, OpenAPI 0.2.0 at https://api.typesafe.ai/openapi.json), for all four question types, round-trips through `sc-agent` without loss.",
  "after": "Unit tests verify that each request and response example in the TypeSafe API documentation (https://docs.typesafe.ai, OpenAPI 0.2.0 at https://api.typesafe.ai/openapi.json), for all four question types, round-trips through `sc-agent-schema` without loss.",
  "reword_justification": "The old sc-agent crate is removed; ADR-SAG-0004 and the phase-m layer-1 boundary name its successors."
}
```

Panel 2:

```json
{
  "record": "REQ-SAG-0201",
  "before": "No crate other than `sc-agent` defines a type that maps to a Jev API field.",
  "after": "No crate other than `sc-agent-schema` defines a type that maps to a Jev API field.",
  "reword_justification": "The old sc-agent crate is removed; ADR-SAG-0004 and the phase-m layer-1 boundary name its successors."
}
```

Actual before → after diff (base f13025de):

```diff
diff --git a/docs/sc-agent-schema/requirements/REQ-SAG-0201.md b/docs/sc-agent-schema/requirements/REQ-SAG-0201.md
index ed882805..3be85650 100644
--- a/docs/sc-agent-schema/requirements/REQ-SAG-0201.md
+++ b/docs/sc-agent-schema/requirements/REQ-SAG-0201.md
@@ -18,8 +18,8 @@ Definitions: The Jev API is the TypeSafe decision API (`POST /v1/systemone`, `GE
 
 **MUST statements:**
 
-- `sc-agent` MUST define every type that maps to the Jev API.
-- `sc-agent` MUST cover 100% of the Jev API request and response.
+- `sc-agent-schema` MUST define every type that maps to the Jev API.
+- `sc-agent-schema` MUST cover 100% of the Jev API request and response.
 
 ### Rationale
 
@@ -31,8 +31,8 @@ Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.
 
 **Acceptance Criteria:**
 
-- [ ] Unit tests verify that each request and response example in the TypeSafe API documentation (https://docs.typesafe.ai, OpenAPI 0.2.0 at https://api.typesafe.ai/openapi.json), for all four question types, round-trips through `sc-agent` without loss.
-- [ ] No crate other than `sc-agent` defines a type that maps to a Jev API field.
+- [ ] Unit tests verify that each request and response example in the TypeSafe API documentation (https://docs.typesafe.ai, OpenAPI 0.2.0 at https://api.typesafe.ai/openapi.json), for all four question types, round-trips through `sc-agent-schema` without loss.
+- [ ] No crate other than `sc-agent-schema` defines a type that maps to a Jev API field.
 
 ### Dependencies
 
```

## ADR-SAG-0001 — docs/sc-agent-types/adr/ADR-SAG-0001.md

Panel 3:

```json
{
  "record": "ADR-SAG-0001",
  "before": "For decision requests, every decision provider receives the same Jev API request body. `sc-agent` holds one provider table and one model table; the model table is its built-in rows plus the rows configuration adds (REQ-SAG-0102), so a new model works without a release. Decision providers implement one decision trait, and LLM providers one LLM trait (JSON in, JSON out). Jev implements the decision trait over SystemOne. One type per wire format, OpenAI-compatible chat/completions and Anthropic-compatible Messages, implements both traits and is shared by every provider of that format. Before a send, the decision implementation adapts the request to its wire format; the reply is decoded back into a Jev API response.",
  "after": "For decision requests, every decision provider receives the same Jev API request body. `sc-agent-config` holds one provider table and one model table; the model table is its built-in rows plus the rows configuration adds (REQ-SAG-0102), so a new model works without a release. Decision providers implement one decision trait, and LLM providers one LLM trait (JSON in, JSON out). Jev implements the decision trait over SystemOne. One type per wire format, OpenAI-compatible chat/completions and Anthropic-compatible Messages, implements both traits and is shared by every provider of that format. Before a send, the decision implementation adapts the request to its wire format; the reply is decoded back into a Jev API response.",
  "reword_justification": "The old sc-agent crate is removed; ADR-SAG-0004 and the phase-m layer-1 boundary name its successors."
}
```

Actual before → after diff (base f13025de):

```diff
diff --git a/docs/sc-agent-types/adr/ADR-SAG-0001.md b/docs/sc-agent-types/adr/ADR-SAG-0001.md
index 4b124ded..90046d50 100644
--- a/docs/sc-agent-types/adr/ADR-SAG-0001.md
+++ b/docs/sc-agent-types/adr/ADR-SAG-0001.md
@@ -29,7 +29,7 @@ Jev, local Jev-compatible runners, Haiku and Luna must answer the same decision
 
 ### Decision
 
-For decision requests, every decision provider receives the same Jev API request body. `sc-agent` holds one provider table and one model table; the model table is its built-in rows plus the rows configuration adds (REQ-SAG-0102), so a new model works without a release. Decision providers implement one decision trait, and LLM providers one LLM trait (JSON in, JSON out). Jev implements the decision trait over SystemOne. One type per wire format, OpenAI-compatible chat/completions and Anthropic-compatible Messages, implements both traits and is shared by every provider of that format. Before a send, the decision implementation adapts the request to its wire format; the reply is decoded back into a Jev API response.
+For decision requests, every decision provider receives the same Jev API request body. `sc-agent-config` holds one provider table and one model table; the model table is its built-in rows plus the rows configuration adds (REQ-SAG-0102), so a new model works without a release. Decision providers implement one decision trait, and LLM providers one LLM trait (JSON in, JSON out). Jev implements the decision trait over SystemOne. One type per wire format, OpenAI-compatible chat/completions and Anthropic-compatible Messages, implements both traits and is shared by every provider of that format. Before a send, the decision implementation adapts the request to its wire format; the reply is decoded back into a Jev API response.
 
 **Key Principles:**
 
```

## REQ-SAG-0601 — docs/sc-agent-types/requirements/REQ-SAG-0601.md

Panel 6:

```json
{
  "record": "REQ-SAG-0601",
  "before": "A provider endpoint is one host reached through one `HttpClient`."
}
```

Actual before → after diff (base f13025de):

```diff
diff --git a/docs/sc-agent-types/requirements/REQ-SAG-0601.md b/docs/sc-agent-types/requirements/REQ-SAG-0601.md
index 83aeedc5..08cab8d7 100644
--- a/docs/sc-agent-types/requirements/REQ-SAG-0601.md
+++ b/docs/sc-agent-types/requirements/REQ-SAG-0601.md
@@ -14,7 +14,7 @@
 
 ### Requirement Statement
 
-Definitions: A busy response is a non-quota HTTP 429, 502 or 529. A send is one transmission of a request; all sends of one request belong to one session. The holdoff is the time a busy request waits before it is resent. `Retry-After` is the HTTP response header that gives that time in seconds. A provider endpoint is one host reached through one `HttpClient`. The not-before time is the earliest moment a send to that endpoint may start.
+Definitions: A busy response is a non-quota HTTP 429, 502 or 529. A send is one transmission of a request; all sends of one request belong to one session. The holdoff is the time a busy request waits before it is resent. `Retry-After` is the HTTP response header that gives that time in seconds.  The not-before time is the earliest moment a send to that endpoint may start.
 
 **MUST statements:**
 
```

## REQ-SAG-0702 — docs/sc-decision-runner/requirements/REQ-SAG-0702.md

Panel 7:

```json
{
  "record": "REQ-SAG-0702",
  "before": "The configured send timeout is 120 s unless configuration sets another value."
}
```

Panel 7:

```json
{
  "record": "REQ-SAG-0702",
  "before": "A Run's `timeout_secs` MUST replace the 120 s default send timeout for that Run."
}
```

Panel 7:

```json
{
  "record": "REQ-SAG-0702",
  "before": "A Rust unit test builds a Run with `timeout_secs` of 30 s and checks its sends use 30 s, not 120 s.",
  "after": "A Rust unit test builds a Run with `timeout_secs` of 30 s and checks its sends use 30 s.",
  "reword_justification": "Delete the now-invalid fixed-default comparison while keeping the override test."
}
```

Actual before → after diff (base f13025de):

```diff
diff --git a/docs/sc-decision-runner/requirements/REQ-SAG-0702.md b/docs/sc-decision-runner/requirements/REQ-SAG-0702.md
index 032d514f..4be40923 100644
--- a/docs/sc-decision-runner/requirements/REQ-SAG-0702.md
+++ b/docs/sc-decision-runner/requirements/REQ-SAG-0702.md
@@ -23,7 +23,6 @@ Definitions:
 - To clamp a value is to replace it with the nearest bound of a range when it falls outside that range.
 - An invalid send timeout is a send timeout that is negative or not a number.
 - An invalid worker count is a worker count below 1.
-- The configured send timeout is 120 s unless configuration sets another value.
 - A model's context is the largest request, in tokens, that the model accepts.
 - The provider's error is the error value `decision.api_status` whose message is the provider's reply text.
 
@@ -31,7 +30,6 @@ Definitions:
 
 - A Run MUST accept an optional send timeout.
 - A Run MUST accept an optional worker count.
-- A Run's `timeout_secs` MUST replace the 120 s default send timeout for that Run.
 - When a Run has an override, every call through that Run MUST use the override in place of the configured value.
 - When a Run has no override, every call through that Run MUST use the configured value.
 - When a Run is given an invalid send timeout, it MUST return an error.
@@ -53,7 +51,7 @@ Different callers in one process need different parallelism and different patien
 **Acceptance Criteria:**
 
 - [ ] A Rust unit test builds a Run with a 10 s send timeout and checks the transport timeout is 10 s.
-- [ ] A Rust unit test builds a Run with `timeout_secs` of 30 s and checks its sends use 30 s, not 120 s.
+- [ ] A Rust unit test builds a Run with `timeout_secs` of 30 s and checks its sends use 30 s.
 - [ ] A Rust unit test builds a Run with a worker count of 2 and checks the batch runs 2 workers.
 - [ ] A Rust unit test runs `decidr send --timeout-secs 10 --batch --workers 2` and checks the Run's send timeout is 10 s and its worker count is 2.
 - [ ] A Rust unit test builds a Run with no override after one with overrides and checks it uses the configured send timeout and worker count.
```

## REQ-SAG-0301 — docs/sc-treesitter/requirements/REQ-SAG-0301.md

Panel 1:

```json
{
  "record": "REQ-SAG-0301",
  "before": "`sc-treesitter` MUST NOT depend on any sc-agent crate other than `sc-agent`, whose error and logging it shares.",
  "after": "`sc-treesitter` MUST NOT depend on sc-agent crates outside layer 1 (ADR-SAG-0004).",
  "reword_justification": "The old sc-agent crate is removed; ADR-SAG-0004 and the phase-m layer-1 boundary name its successors."
}
```

Panel 1:

```json
{
  "record": "REQ-SAG-0301",
  "before": "`cargo tree -p sc-treesitter` lists no sc-agent crate other than `sc-agent`.",
  "after": "`cargo tree -p sc-treesitter` lists no sc-agent crate outside layer 1 (ADR-SAG-0004).",
  "reword_justification": "The old sc-agent crate is removed; ADR-SAG-0004 and the phase-m layer-1 boundary name its successors."
}
```

Actual before → after diff (base f13025de):

```diff
diff --git a/docs/sc-treesitter/requirements/REQ-SAG-0301.md b/docs/sc-treesitter/requirements/REQ-SAG-0301.md
index 64f43b1f..76c2f599 100644
--- a/docs/sc-treesitter/requirements/REQ-SAG-0301.md
+++ b/docs/sc-treesitter/requirements/REQ-SAG-0301.md
@@ -16,7 +16,7 @@
 
 **MUST NOT statements:**
 
-- `sc-treesitter` MUST NOT depend on any sc-agent crate other than `sc-agent`, whose error and logging it shares.
+- `sc-treesitter` MUST NOT depend on sc-agent crates outside layer 1 (ADR-SAG-0004).
 - `sc-treesitter` MUST NOT contain agent or decision-model code.
 
 ### Rationale
@@ -29,4 +29,4 @@ Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.
 
 **Acceptance Criteria:**
 
-- [ ] `cargo tree -p sc-treesitter` lists no sc-agent crate other than `sc-agent`.
\ No newline at end of file
+- [ ] `cargo tree -p sc-treesitter` lists no sc-agent crate outside layer 1 (ADR-SAG-0004).
\ No newline at end of file
```

