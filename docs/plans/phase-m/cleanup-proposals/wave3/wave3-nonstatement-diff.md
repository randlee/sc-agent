# Wave 3 approved changes and record diffs

Panels 1–10 approved; 11–13 rejected. REQ-SAG-0502 record deletion was separately approved. Includes all changed records and actual git diffs; manual review is required for non-statement fields.

## ADR-SAG-0002 — docs/adr/ADR-SAG-0002.md

Panel 6:

```json
{
  "record": "ADR-SAG-0002",
  "before": "Session logs are never rotated or deleted."
}
```

Actual before → after diff (base d206b49d):

```diff
diff --git a/docs/adr/ADR-SAG-0002.md b/docs/adr/ADR-SAG-0002.md
index 67bc142d..05978ef3 100644
--- a/docs/adr/ADR-SAG-0002.md
+++ b/docs/adr/ADR-SAG-0002.md
@@ -40,7 +40,6 @@ Session logs load into a local SQLite database.
 
 **Key Principles:**
 
-- Session logs are never rotated or deleted.
 
 ### Rationale
 
```

## ADR-SAG-0004 — docs/adr/ADR-SAG-0004.md

Panel 9:

```json
{
  "record": "ADR-SAG-0004",
  "before": "Crates are in four layers.\n\n| Layer | Crates |\n|---|---|\n| 1, core types and traits | `sc-agent-schema`, `sc-agent-types`, `sc-agent-config`, `sc-agent-sqlite`, `sc-agent-log`, `sc-agent-http` |\n| 2, one crate per API shape | `sc-decision-systemone`, `sc-anthropic`, `sc-openai` |\n| 3, shared behaviour and the API | `sc-decision-runner`, `sc-llm` |\n| 4, thin public surface | the `decidr` CLI, the Python wheel |\n\nA crate depends only on crates in lower layers. Inside layer 1 a crate depends only on the crates listed for it:\n\n| Layer-1 crate | Depends on |\n|---|---|\n| `sc-agent-schema` | nothing |\n| `sc-agent-types` | `sc-agent-schema` |\n| `sc-agent-config` | `sc-agent-types` |\n| `sc-agent-sqlite` | `sc-agent-schema`, `sc-agent-types` |\n| `sc-agent-log` | `sc-agent-schema`, `sc-agent-types`, `sc-agent-config`, `sc-agent-sqlite` |\n| `sc-agent-http` | `sc-agent-types` |\n\n`sitr` on `sc-treesitter` is a separate stack. Behaviour shared by crates in one layer is placed in a lower layer. A difference between them stays in the higher layer. A provider, a model and a URL are data: adding one changes configuration and no Rust code. An error may carry more fields.",
  "after": "Crates are in four layers.\n\n| Layer | Crates |\n|---|---|\n| 1, core types and traits | `sc-agent-schema`, `sc-agent-types`, `sc-agent-config`, `sc-agent-sqlite`, `sc-agent-log`, `sc-agent-http` |\n| 2, one crate per API shape | `sc-decision-systemone`, `sc-anthropic`, `sc-openai` |\n| 3, shared behaviour and the API | `sc-decision-runner`, `sc-llm` |\n| 4, thin public surface | the `decidr` CLI, the Python wheel |\n\nA crate depends only on crates in lower layers. Inside layer 1 a crate depends only on the crates listed for it:\n\n| Layer-1 crate | Depends on |\n|---|---|\n| `sc-agent-schema` | nothing |\n| `sc-agent-types` | `sc-agent-schema` |\n| `sc-agent-config` | `sc-agent-types` |\n| `sc-agent-sqlite` | `sc-agent-schema`, `sc-agent-types` |\n| `sc-agent-log` | `sc-agent-schema`, `sc-agent-types`, `sc-agent-config`, `sc-agent-sqlite` |\n| `sc-agent-http` | `sc-agent-types` |\n\n`sitr` on `sc-treesitter` is a separate stack. Behaviour shared by crates in one layer is placed in a lower layer. A difference between them stays in the higher layer. A provider, a model and a URL are data: adding one changes configuration and no Rust code."
}
```

Actual before → after diff (base d206b49d):

```diff
diff --git a/docs/adr/ADR-SAG-0004.md b/docs/adr/ADR-SAG-0004.md
index ceee49f1..1fd450cc 100644
--- a/docs/adr/ADR-SAG-0004.md
+++ b/docs/adr/ADR-SAG-0004.md
@@ -51,7 +51,7 @@ A crate depends only on crates in lower layers. Inside layer 1 a crate depends o
 | `sc-agent-log` | `sc-agent-schema`, `sc-agent-types`, `sc-agent-config`, `sc-agent-sqlite` |
 | `sc-agent-http` | `sc-agent-types` |
 
-`sitr` on `sc-treesitter` is a separate stack. Behaviour shared by crates in one layer is placed in a lower layer. A difference between them stays in the higher layer. A provider, a model and a URL are data: adding one changes configuration and no Rust code. An error may carry more fields.
+`sitr` on `sc-treesitter` is a separate stack. Behaviour shared by crates in one layer is placed in a lower layer. A difference between them stays in the higher layer. A provider, a model and a URL are data: adding one changes configuration and no Rust code.
 
 **Key Principles:**
 
```

## ADR-SAG-0021 — docs/adr/ADR-SAG-0021.md

Panel 1:

```json
{
  "record": "ADR-SAG-0021",
  "before": "**One Logger per process, owned by the entry point.** The entry point is the CLI's `main`, or, for a Python app, its sc-compose generated client. The entry point obtains one sc-observability `Logger`, keeps it for the life of the process and gives it to each Run it creates (ADR-SAG-0019 decision 14); the Run passes it to every decision call, flushes it after each call and on exit, and never shuts down a Logger it borrowed. The generated client has no close operation. Library code never builds a Logger of its own while one is injected, and never forwards records to Python `logging`.\n\n**The wheel exposes the crate's Logger.** Python may write its own records to it and gives it to the Run of its sc-decidr calls; Rust receives its own Logger object back, so no record crosses a bridge and the process has one queue.\n\n**Defaults.** Every decision and sitr call is logged.\n\n**Session log.** The session log is always on and is not configurable. No Logger sits between sc-agent and the session sink, and the session sink never receives a general-log record. Callers inject no session Logger and cannot replace the session sink.\n\n**Paths.** The log root is `~/.sc-agent`. One function returns a CLI's log root. The CLIs and the wheel call that function; nothing else computes a log path.\n\n| Entry point | General log |\n|---|---|\n| `decidr` CLI | `logs/decidr.log.jsonl` |\n| `sitr` CLI | `logs/sitr.log.jsonl` |\n| `plan-anchor` (generated client) | `logs/plan-anchor.log.jsonl` |\n| `judge-jev` (generated client) | `logs/judge-jev.log.jsonl`, holding its decidr and sitr records |\n\nA wheel is not an entry point and has no row: it writes to the Logger its caller injects. Every entry point has a row and every cell is filled. The table is updated when an entry point is added.",
  "after": "**One Logger per process, owned by the entry point.** The entry point is the CLI's `main`, or, for a Python app, its sc-compose generated client. The entry point obtains one sc-observability `Logger`, keeps it for the life of the process and gives it to each Run it creates (ADR-SAG-0019 decision 14); the Run passes it to every decision call, flushes it after each call and on exit, and never shuts down a Logger it borrowed. The generated client has no close operation. Library code never forwards records to Python `logging`.\n\n**The wheel exposes the crate's Logger.** Python may write its own records to it and gives it to the Run of its sc-decidr calls; Rust receives its own Logger object back, so no record crosses a bridge and the process has one queue.\n\n**Session log.** The session log is always on and is not configurable. No Logger sits between sc-agent and the session sink, and the session sink never receives a general-log record. Callers inject no session Logger and cannot replace the session sink.\n\n**Paths.** The log root is `~/.sc-agent`. One function returns a CLI's log root. The CLIs and the wheel call that function; nothing else computes a log path.\n\n| Entry point | General log |\n|---|---|\n| `decidr` CLI | `logs/decidr.log.jsonl` |\n| `sitr` CLI | `logs/sitr.log.jsonl` |\n| `plan-anchor` (generated client) | `logs/plan-anchor.log.jsonl` |\n| `judge-jev` (generated client) | `logs/judge-jev.log.jsonl`, holding its decidr and sitr records |\n\nA wheel is not an entry point and has no row (REQ-SAG-0008). Every entry point has a row and every cell is filled. The table is updated when an entry point is added.",
  "keeps": "The Rust API MUST accept an injected general Logger.",
  "reword_justification": "Pure deletion except the added \"(REQ-SAG-0008)\", which the owner decision says to leave where the text would not read without it. The wheel sentence reads \"A wheel is not an entry point and has no row\" once the injected-Logger clause is gone. The Defaults paragraph (ANC-005 excess 0.77) is also deleted in this same decision-block change, so the block has one approved before/after."
}
```

Panel 2:

```json
{
  "record": "ADR-SAG-0021",
  "before": "Fixed paths keep every log in one known place for audit, and a separate `sessions/` tree lets tools and the later SQLite load read every session with a path glob.",
  "after": "Fixed paths keep every log in one known place for audit.",
  "reword_justification": "Pure deletion of the trailing clause. The sentence ends at its first clause."
}
```

Panel 2:

```json
{
  "record": "ADR-SAG-0021",
  "before": "`sessions/<repo>/<agent_role>/<project>/` selects one agent's work in one phase with a path glob."
}
```

Actual before → after diff (base d206b49d):

```diff
diff --git a/docs/adr/ADR-SAG-0021.md b/docs/adr/ADR-SAG-0021.md
index 700436eb..a37b879a 100644
--- a/docs/adr/ADR-SAG-0021.md
+++ b/docs/adr/ADR-SAG-0021.md
@@ -38,12 +38,10 @@ Every general-log record of a process must reach one Logger that the process's e
 
 ### Decision
 
-**One Logger per process, owned by the entry point.** The entry point is the CLI's `main`, or, for a Python app, its sc-compose generated client. The entry point obtains one sc-observability `Logger`, keeps it for the life of the process and gives it to each Run it creates (ADR-SAG-0019 decision 14); the Run passes it to every decision call, flushes it after each call and on exit, and never shuts down a Logger it borrowed. The generated client has no close operation. Library code never builds a Logger of its own while one is injected, and never forwards records to Python `logging`.
+**One Logger per process, owned by the entry point.** The entry point is the CLI's `main`, or, for a Python app, its sc-compose generated client. The entry point obtains one sc-observability `Logger`, keeps it for the life of the process and gives it to each Run it creates (ADR-SAG-0019 decision 14); the Run passes it to every decision call, flushes it after each call and on exit, and never shuts down a Logger it borrowed. The generated client has no close operation. Library code never forwards records to Python `logging`.
 
 **The wheel exposes the crate's Logger.** Python may write its own records to it and gives it to the Run of its sc-decidr calls; Rust receives its own Logger object back, so no record crosses a bridge and the process has one queue.
 
-**Defaults.** Every decision and sitr call is logged.
-
 **Session log.** The session log is always on and is not configurable. No Logger sits between sc-agent and the session sink, and the session sink never receives a general-log record. Callers inject no session Logger and cannot replace the session sink.
 
 **Paths.** The log root is `~/.sc-agent`. One function returns a CLI's log root. The CLIs and the wheel call that function; nothing else computes a log path.
@@ -55,7 +53,7 @@ Every general-log record of a process must reach one Logger that the process's e
 | `plan-anchor` (generated client) | `logs/plan-anchor.log.jsonl` |
 | `judge-jev` (generated client) | `logs/judge-jev.log.jsonl`, holding its decidr and sitr records |
 
-A wheel is not an entry point and has no row: it writes to the Logger its caller injects. Every entry point has a row and every cell is filled. The table is updated when an entry point is added.
+A wheel is not an entry point and has no row (REQ-SAG-0008). Every entry point has a row and every cell is filled. The table is updated when an entry point is added.
 
 **Key Principles:**
 
@@ -65,13 +63,12 @@ A wheel is not an entry point and has no row: it writes to the Logger its caller
 
 ### Rationale
 
-The entry point is the only code that knows the process's lifetime, so it is the only correct owner of the Logger: it obtains the Logger before the first general-log record and flushes after each call. Exposing the crate's own Logger from the wheel keeps one copy and one queue in the process and needs no Python package. Fixed paths keep every log in one known place for audit, and a separate `sessions/` tree lets tools and the later SQLite load read every session with a path glob. The session log is the record of every successful Jev query from every tool, so it cannot be turned off and is never rotated; it stays small enough because `project` changes over time.
+The entry point is the only code that knows the process's lifetime, so it is the only correct owner of the Logger: it obtains the Logger before the first general-log record and flushes after each call. Exposing the crate's own Logger from the wheel keeps one copy and one queue in the process and needs no Python package. Fixed paths keep every log in one known place for audit. The session log is the record of every successful Jev query from every tool, so it cannot be turned off and is never rotated; it stays small enough because `project` changes over time.
 
 ### Consequences
 
 **Positive:**
 
-- `sessions/<repo>/<agent_role>/<project>/` selects one agent's work in one phase with a path glob.
 
 **Negative:**
 
```

## REQ-SAG-0003 — docs/requirements/REQ-SAG-0003.md

Panel 3:

```json
{
  "record": "REQ-SAG-0003",
  "before": "A session log is the record of every session; a session is one model request with its own ULID `session_id`, and every send of that request, including busy resends, belongs to it. "
}
```

Panel 3:

```json
{
  "record": "REQ-SAG-0003",
  "before": "A unit test sets `<CLIENT>_LOG_ROOT` to a test folder, makes one sc-decidr call, and finds the general log and session rows under that folder and nothing under `~/.sc-agent/`.",
  "after": "A unit test sets `<CLIENT>_LOG_ROOT` to a test folder, makes one sc-decidr call, and finds the general log under that folder and nothing under `~/.sc-agent/`.",
  "reword_justification": "Pure deletion of \"and session rows\". Nothing is added."
}
```

Actual before → after diff (base d206b49d):

```diff
diff --git a/docs/requirements/REQ-SAG-0003.md b/docs/requirements/REQ-SAG-0003.md
index 35f4e824..44eb262c 100644
--- a/docs/requirements/REQ-SAG-0003.md
+++ b/docs/requirements/REQ-SAG-0003.md
@@ -14,7 +14,7 @@
 
 ### Requirement Statement
 
-Definitions: sc-agent is the crates and CLIs of this repository. A CLI is one of the command-line programs decidr or sitr; `<cli>` is its name in lower case and `<CLI>` in upper case. A Logger is an sc-observability logger that a caller passes to a CLI's library entry point. The general log is the diagnostic log of one entry point (ADR-SAG-0021); decidr's is `decidr.log.jsonl` and sitr's is `sitr.log.jsonl`. A session log is the record of every session; a session is one model request with its own ULID `session_id`, and every send of that request, including busy resends, belongs to it. The generated client is the Python module a consumer renders from the sc-decidr wheel's sc-compose template (REQ-SAG-0018). The client name is the consumer's product name, a constant in the generated client, and equals its `agent_role` (REQ-SAG-0004), such as `plan-anchor` or `judge-jev`. The client Logger is the Logger the generated client obtains from the wheel under the client name (REQ-SAG-0008). `<CLIENT>_LOG_ROOT` is the environment variable named by the client name uppercased with hyphens replaced by underscores. The client's logs are the general log the client Logger writes.
+Definitions: sc-agent is the crates and CLIs of this repository. A CLI is one of the command-line programs decidr or sitr; `<cli>` is its name in lower case and `<CLI>` in upper case. A Logger is an sc-observability logger that a caller passes to a CLI's library entry point. The general log is the diagnostic log of one entry point (ADR-SAG-0021); decidr's is `decidr.log.jsonl` and sitr's is `sitr.log.jsonl`. The generated client is the Python module a consumer renders from the sc-decidr wheel's sc-compose template (REQ-SAG-0018). The client name is the consumer's product name, a constant in the generated client, and equals its `agent_role` (REQ-SAG-0004), such as `plan-anchor` or `judge-jev`. The client Logger is the Logger the generated client obtains from the wheel under the client name (REQ-SAG-0008). `<CLIENT>_LOG_ROOT` is the environment variable named by the client name uppercased with hyphens replaced by underscores. The client's logs are the general log the client Logger writes.
 
 **MUST statements:**
 
@@ -35,7 +35,7 @@ Fixed default log paths let any tool find a CLI's general log without configurat
 - [ ] A CLI run of decidr with nothing configured writes `~/.sc-agent/logs/decidr.log.jsonl`.
 - [ ] A CLI run of sitr with nothing configured writes `~/.sc-agent/logs/sitr.log.jsonl`.
 - [ ] A CLI run of decidr with `DECIDR_LOG_ROOT` set to `<dir>` writes `<dir>/logs/decidr.log.jsonl`.
-- [ ] A unit test sets `<CLIENT>_LOG_ROOT` to a test folder, makes one sc-decidr call, and finds the general log and session rows under that folder and nothing under `~/.sc-agent/`.
+- [ ] A unit test sets `<CLIENT>_LOG_ROOT` to a test folder, makes one sc-decidr call, and finds the general log under that folder and nothing under `~/.sc-agent/`.
 - [ ] Inspection of `rg -n 'rotat|prune|retention' crates/` shows no code that removes a general log.
 ### Dependencies
 
```

## REQ-SAG-0005 — docs/requirements/REQ-SAG-0005.md

Panel 4:

```json
{
  "record": "REQ-SAG-0005",
  "before": "Definitions: JSON is JavaScript Object Notation (RFC 8259). JSONL is newline-delimited JSON: one JSON object per line. A query is one decision request sent through `send`, or one request of a `send_batch` call. A query's session log is the session rows in the repository's SQLite database. A session row is the record of one query whose model call succeeded and its result. A failed call is one that ends in an error (auth, busy, quota, network or cancel). A Run is the context object through which every query is sent (ADR-SAG-0019 decision 14). A link record is the one line of a run log that ties a Run to the session row that answered one of its queries.",
  "after": "Definitions: A query is one decision request sent through `send`, or one request of a `send_batch` call. A query's session log is the session rows in the repository's SQLite database. A session row is the record of one query whose model call succeeded and its result. A failed call is one that ends in an error (auth, busy, quota, network or cancel)."
}
```

Panel 4:

```json
{
  "record": "REQ-SAG-0005",
  "before": "A batch of 3 through a Run adds 3 link records to `runs.jsonl`."
}
```

Panel 5:

```json
{
  "record": "REQ-SAG-0005",
  "before": "Every successfully answered query from every tool lands in the session log, while errors go to the general log, so a tool references a row by `session_id` instead of copying the query or the response. The run log records which Run each row answered, because one row can answer many Runs through cache hits. What a row and a link record hold, and that both logs are never rotated or pruned, is in ADR-SAG-0021 (Session log).",
  "after": "Every successfully answered query from every tool lands in the session log, while errors go to the general log."
}
```

Actual before → after diff (base d206b49d):

```diff
diff --git a/docs/requirements/REQ-SAG-0005.md b/docs/requirements/REQ-SAG-0005.md
index dbf415ab..5a7f7500 100644
--- a/docs/requirements/REQ-SAG-0005.md
+++ b/docs/requirements/REQ-SAG-0005.md
@@ -14,7 +14,7 @@
 
 ### Requirement Statement
 
-Definitions: JSON is JavaScript Object Notation (RFC 8259). JSONL is newline-delimited JSON: one JSON object per line. A query is one decision request sent through `send`, or one request of a `send_batch` call. A query's session log is the session rows in the repository's SQLite database. A session row is the record of one query whose model call succeeded and its result. A failed call is one that ends in an error (auth, busy, quota, network or cancel). A Run is the context object through which every query is sent (ADR-SAG-0019 decision 14). A link record is the one line of a run log that ties a Run to the session row that answered one of its queries.
+Definitions: A query is one decision request sent through `send`, or one request of a `send_batch` call. A query's session log is the session rows in the repository's SQLite database. A session row is the record of one query whose model call succeeded and its result. A failed call is one that ends in an error (auth, busy, quota, network or cancel).
 
 **MUST statements:**
 
@@ -26,7 +26,7 @@ Definitions: JSON is JavaScript Object Notation (RFC 8259). JSONL is newline-del
 
 ### Rationale
 
-Every successfully answered query from every tool lands in the session log, while errors go to the general log, so a tool references a row by `session_id` instead of copying the query or the response. The run log records which Run each row answered, because one row can answer many Runs through cache hits. What a row and a link record hold, and that both logs are never rotated or pruned, is in ADR-SAG-0021 (Session log).
+Every successfully answered query from every tool lands in the session log, while errors go to the general log.
 
 ### Success Criteria
 
@@ -37,7 +37,6 @@ Every successfully answered query from every tool lands in the session log, whil
 - [ ] A `decidr` CLI send with `repo` `github.com/randlee/sc-agent`, `agent_role` `rust-developer` and `project` `phase-b` adds one row.
 - [ ] A query sent four times after three busy responses adds one row.
 - [ ] A send that fails with a 401 adds no row.
-- [ ] A batch of 3 through a Run adds 3 link records to `runs.jsonl`.
 
 ### Dependencies
 
```

## REQ-SAG-0102 — docs/sc-agent-config/requirements/REQ-SAG-0102.md

Panel 7:

```json
{
  "record": "REQ-SAG-0102",
  "before": "A full model id is a row's fixed model id, such as `claude-haiku-5-5`."
}
```

Panel 7:

```json
{
  "record": "REQ-SAG-0102",
  "before": "A model's published release date is the date its maker announced the model as available."
}
```

Panel 7:

```json
{
  "record": "REQ-SAG-0102",
  "before": "A catalog name is a provider name, a short name or a model id. To branch on a catalog name is to compare it with a string literal to choose what the code does."
}
```

Panel 7:

```json
{
  "record": "REQ-SAG-0102",
  "before": "When a new model is released, short names such as `haiku`, `luna`, `opus` and `sol` must launch it immediately. Hard-coded rows go stale quickly, so configuration can add rows, and a configured row wins its short name (owner ruling 2026-11-25). When several providers serve the newest row, REQ-SAG-0103 orders them. Provider and model are values carried in typed data, not names to branch on.",
  "after": "When a new model is released, short names such as `haiku`, `luna`, `opus` and `sol` must launch it immediately. Hard-coded rows go stale quickly, so configuration can add rows, and a configured row wins its short name (owner ruling 2026-11-25)."
}
```

Panel 7:

```json
{
  "record": "REQ-SAG-0102",
  "before": "A unit test verifies that selecting a built-in row's full model id returns that row."
}
```

Panel 7:

```json
{
  "record": "REQ-SAG-0102",
  "before": "A unit test verifies that every built-in row has a release date."
}
```

Panel 7:

```json
{
  "record": "REQ-SAG-0102",
  "before": "A search of `crates/sc-agent/src` finds no comparison of a catalog name with a string literal outside the model and provider tables."
}
```

Actual before → after diff (base d206b49d):

```diff
diff --git a/docs/sc-agent-config/requirements/REQ-SAG-0102.md b/docs/sc-agent-config/requirements/REQ-SAG-0102.md
index ddaa44c9..4714057d 100644
--- a/docs/sc-agent-config/requirements/REQ-SAG-0102.md
+++ b/docs/sc-agent-config/requirements/REQ-SAG-0102.md
@@ -1,20 +1,20 @@
 # Requirement: Model catalog: built-in and configured model rows
 
-**Status:** Approved  
-**Version:** 0.9.0  
-**Created:** 2026-11-09  
-**Last Updated:** 2026-11-26  
-**Owner:** Rand Lee  
+**Status:** Approved
+**Version:** 0.9.0
+**Created:** 2026-11-09
+**Last Updated:** 2026-11-26
+**Owner:** Rand Lee
 
 ---
 
 ## REQ-SAG-0102: Model catalog: built-in and configured model rows
 
-**Status:** Approved  
+**Status:** Approved
 
 ### Requirement Statement
 
-Definitions: `sc-agent` is the program this record governs. The model table is the list of models built into `sc-agent`, together with the rows configuration adds. Each row has a short name, a fixed model id, a release date and a provider. A built-in model is a row built into `sc-agent`, not added by configuration. A full model id is a row's fixed model id, such as `claude-haiku-5-5`. A model's published release date is the date its maker announced the model as available. A catalog name is a provider name, a short name or a model id. To branch on a catalog name is to compare it with a string literal to choose what the code does.
+Definitions: `sc-agent` is the program this record governs. The model table is the list of models built into `sc-agent`, together with the rows configuration adds. Each row has a short name, a fixed model id, a release date and a provider. A built-in model is a row built into `sc-agent`, not added by configuration.
 
 **MUST statements:**
 
@@ -24,7 +24,7 @@ Definitions: `sc-agent` is the program this record governs. The model table is t
 
 ### Rationale
 
-When a new model is released, short names such as `haiku`, `luna`, `opus` and `sol` must launch it immediately. Hard-coded rows go stale quickly, so configuration can add rows, and a configured row wins its short name (owner ruling 2026-11-25). When several providers serve the newest row, REQ-SAG-0103 orders them. Provider and model are values carried in typed data, not names to branch on.
+When a new model is released, short names such as `haiku`, `luna`, `opus` and `sol` must launch it immediately. Hard-coded rows go stale quickly, so configuration can add rows, and a configured row wins its short name (owner ruling 2026-11-25).
 
 Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.
 
@@ -34,9 +34,6 @@ Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.
 
 - [ ] A unit test verifies that, with a configuration row added, the built-in rows are sorted by release date, newest first, and the configuration row is selected for its short name.
 - [ ] A unit test verifies that, of two rows sharing a short name, the short name resolves to the row with the later release date.
-- [ ] A unit test verifies that selecting a built-in row's full model id returns that row.
-- [ ] A unit test verifies that every built-in row has a release date.
-- [ ] A search of `crates/sc-agent/src` finds no comparison of a catalog name with a string literal outside the model and provider tables.
 
 ### Dependencies
 
```

## REQ-SAG-0103 — docs/sc-agent-types/requirements/REQ-SAG-0103.md

Panel 8:

```json
{
  "record": "REQ-SAG-0103",
  "before": "A key is the secret credential a provider requires before it accepts a request; a keyless provider requires none.",
  "after": "A key is the secret credential a provider requires before it accepts a request."
}
```

Panel 8:

```json
{
  "record": "REQ-SAG-0103",
  "before": "The OpenAI API is the request service run by OpenAI."
}
```

Panel 8:

```json
{
  "record": "REQ-SAG-0103",
  "before": "The owner uses OpenRouter, Nous, Together, OpenAI and Anthropic today, and one model can be served by more than one provider. Making the caller pick a provider per call is poor UX and unreliable over time.",
  "after": "The owner uses OpenRouter, Nous, Together, OpenAI and Anthropic today, and one model can be served by more than one provider."
}
```

Panel 8:

```json
{
  "record": "REQ-SAG-0103",
  "before": "Unit test: with no provider configured, a model served by a keyless provider and a keyed provider goes to the keyless one."
}
```

Panel 8:

```json
{
  "record": "REQ-SAG-0103",
  "before": "Unit test: with no provider configured and only the `openrouter` key found, a `haiku` request goes to `openrouter`."
}
```

Panel 8:

```json
{
  "record": "REQ-SAG-0103",
  "before": "Unit test: requests can be sent through `together` and through `openrouter`."
}
```

Panel 8:

```json
{
  "record": "REQ-SAG-0103",
  "before": "Unit test: a request that names only a model, with no provider, is sent."
}
```

Panel 8:

```json
{
  "record": "REQ-SAG-0103",
  "before": "Unit test: the provider that sends to the OpenAI API is named `openai`."
}
```

Actual before → after diff (base d206b49d):

```diff
diff --git a/docs/sc-agent-types/requirements/REQ-SAG-0103.md b/docs/sc-agent-types/requirements/REQ-SAG-0103.md
index 5f009bc1..46d990f1 100644
--- a/docs/sc-agent-types/requirements/REQ-SAG-0103.md
+++ b/docs/sc-agent-types/requirements/REQ-SAG-0103.md
@@ -1,20 +1,20 @@
 # Requirement: Provider and model are separate
 
-**Status:** Approved  
-**Version:** 0.5.0  
-**Created:** 2026-11-09  
-**Last Updated:** 2026-11-25  
-**Owner:** Rand Lee  
+**Status:** Approved
+**Version:** 0.5.0
+**Created:** 2026-11-09
+**Last Updated:** 2026-11-25
+**Owner:** Rand Lee
 
 ---
 
 ## REQ-SAG-0103: Provider and model are separate
 
-**Status:** Approved  
+**Status:** Approved
 
 ### Requirement Statement
 
-Definitions: sc-agent is this project's client library and command-line tool that sends model requests. A provider is the service a request is sent to, such as OpenRouter, Nous, Together, OpenAI or Anthropic. A model is what that provider runs. A model id is the name a provider uses for a model, such as `anthropic/claude-haiku-5.5` at OpenRouter. A short name is the name a caller uses for a model, such as `haiku`. The model table is the list of models sc-agent can send to, one row per model and provider (REQ-SAG-0102). A key is the secret credential a provider requires before it accepts a request; a keyless provider requires none. The OpenAI API is the request service run by OpenAI.
+Definitions: sc-agent is this project's client library and command-line tool that sends model requests. A provider is the service a request is sent to, such as OpenRouter, Nous, Together, OpenAI or Anthropic. A model is what that provider runs. A model id is the name a provider uses for a model, such as `anthropic/claude-haiku-5.5` at OpenRouter. A short name is the name a caller uses for a model, such as `haiku`. The model table is the list of models sc-agent can send to, one row per model and provider (REQ-SAG-0102). A key is the secret credential a provider requires before it accepts a request.
 
 **MUST statements:**
 
@@ -25,7 +25,7 @@ Definitions: sc-agent is this project's client library and command-line tool tha
 
 ### Rationale
 
-The owner uses OpenRouter, Nous, Together, OpenAI and Anthropic today, and one model can be served by more than one provider. Making the caller pick a provider per call is poor UX and unreliable over time.
+The owner uses OpenRouter, Nous, Together, OpenAI and Anthropic today, and one model can be served by more than one provider.
 
 Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.
 
@@ -37,8 +37,3 @@ Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.
 - [ ] Unit test: a short name served by two providers is the same string for both rows.
 - [ ] Unit test: the short name `haiku` selects the same model through two different providers, and each sends its own id: `claude-haiku-5-5` through `anthropic` and `anthropic/claude-haiku-5.5` through `openrouter`.
 - [ ] Unit test: with `openrouter` configured for `haiku` and the `anthropic` key also found, a `haiku` request goes to `openrouter`.
-- [ ] Unit test: with no provider configured, a model served by a keyless provider and a keyed provider goes to the keyless one.
-- [ ] Unit test: with no provider configured and only the `openrouter` key found, a `haiku` request goes to `openrouter`.
-- [ ] Unit test: requests can be sent through `together` and through `openrouter`.
-- [ ] Unit test: a request that names only a model, with no provider, is sent.
-- [ ] Unit test: the provider that sends to the OpenAI API is named `openai`.
```

## REQ-SAG-0502 — docs/sc-llm/requirements/REQ-SAG-0502.md

Panel 10:

```json
{
  "record": "REQ-SAG-0502",
  "before": "sc-agent MUST be able to send a request to any LLM a configured provider serves."
}
```

Actual before → after diff (base d206b49d):

```diff
diff --git a/docs/sc-llm/requirements/REQ-SAG-0502.md b/docs/sc-llm/requirements/REQ-SAG-0502.md
deleted file mode 100644
index a96f331b..00000000
--- a/docs/sc-llm/requirements/REQ-SAG-0502.md
+++ /dev/null
@@ -1,37 +0,0 @@
-# Requirement: sc-agent can launch any LLM
-
-**Status:** Approved  
-**Version:** 0.1.1  
-**Created:** 2026-11-09  
-**Last Updated:** 2026-11-24  
-**Owner:** Rand Lee  
-
----
-
-## REQ-SAG-0502: sc-agent can launch any LLM
-
-**Status:** Approved  
-
-### Requirement Statement
-
-Definitions: LLM means large language model. A provider is the service a request is sent to, such as OpenRouter, Nous, Together, OpenAI or Anthropic. A decision model is a model used for decision requests, such as Jev. sc-agent is the product provided by this repository.
-
-**MUST statements:**
-
-- sc-agent MUST be able to send a request to any LLM a configured provider serves.
-
-### Rationale
-
-Decision models are a small part of what sc-agent does.
-
-### Success Criteria
-
-**Acceptance Criteria:**
-
-- [ ] A unit test verifies that sc-agent sends a request to a non-decision LLM selected by short name and returns its response.
-
-### Dependencies
-
-**Related:**
-
-- REQ-SAG-0103
```

