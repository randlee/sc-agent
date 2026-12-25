# Wave 2 approved changes and actual record diffs

Includes all approved changes for each modified record, including indexed statements and non-statement fields; owner-changed panels 1 and 22 are governed by their verbatim approval reply. The two approved schema sentences are included in actual diffs. This is comparison evidence, not an independent verifier pass.

## Controlling owner changes

The panels below reproduce the original candidates; the actual changes are governed by these decisions:

- Panel 1: as proposed, except the first replacement reads "A query's session log is the session rows in the repository's SQLite database." (the run-log clause is deleted, not kept as JSONL).
- Panel 22: delete only "When an `HttpClient` receives a busy reply from a host, the `HttpClient` MUST set a not-before time shared by every send through that client to that host."; the other three statements stay.


## ADR-SAG-0002 — docs/adr/ADR-SAG-0002.md

Panel 3 (approved):

```json
{
  "record": "ADR-SAG-0002",
  "before": "Session logs must be separable by repository, type of work and project, kept indefinitely, and storable long term on a server.",
  "after": "Session logs must be separable by repository, type of work and project, kept indefinitely."
}
```

Panel 3 (approved):

```json
{
  "record": "ADR-SAG-0002",
  "before": "Every row describes itself, so it stays meaningful when moved or loaded."
}
```

Panel 4 (approved):

```json
{
  "record": "ADR-SAG-0002",
  "before": "Session logs are JSONL first, then SQLite with server sync",
  "after": "Session logs load into SQLite",
  "reword_justification": "The title cannot be deleted, so 'JSONL first, then SQLite with server sync' becomes 'load into SQLite' to match the Decision. In the Rationale, deleting the first sentence and the clause 'Self-describing rows load into SQLite without parsing paths, and' leaves 'SQLite' to start the sentence; that is the only non-deletion change."
}
```

Panel 4 (approved):

```json
{
  "record": "ADR-SAG-0002",
  "before": "JSONL is simple to write and to read with the owner's tools now. Self-describing rows load into SQLite without parsing paths, and SQLite gives indexed retrieval of a response by its question digest.",
  "after": "SQLite gives indexed retrieval of a response by its question digest."
}
```

Panel 4 (approved):

```json
{
  "record": "ADR-SAG-0002",
  "before": "Path globs select a repository, role or project without opening files."
}
```

Panel 4 (approved):

```json
{
  "record": "ADR-SAG-0002",
  "before": "Until the SQLite stage, retrieving a response by digest needs a load of the JSONL rows."
}
```

Panel 5 (approved):

```json
{
  "record": "ADR-SAG-0002",
  "before": "#### Alternative 1: One JSONL file per session\n\n**Description:**\n\nWrite each session to its own file named by its ULID.\n\n**Pros:**\n\n- One writer per file.\n\n**Cons:**\n\n- A task of 40,000 sessions creates 40,000 files.\n\n**Why Rejected:**\n\nTasks create tens of thousands of single-query sessions."
}
```

Panel 5 (approved):

```json
{
  "record": "ADR-SAG-0002",
  "before": "#### Alternative 2: One JSONL file per run\n\n**Description:**\n\nWrite each caller run to its own file.\n\n**Pros:**\n\n- Files never grow across runs.\n\n**Cons:**\n\n- Thousands of runs leave thousands of files in one folder.\n\n**Why Rejected:**\n\nToo many files; a project's sessions belong together."
}
```

Panel 5 (approved):

```json
{
  "record": "ADR-SAG-0002",
  "before": "#### Alternative 3: Encode repo, project and role in one hyphenated name\n\n**Description:**\n\nName logs `<repo>-<project>-<agent_role>`.\n\n**Pros:**\n\n- Short names.\n\n**Cons:**\n\n- Repository names contain hyphens, so the parts cannot be recovered from the name.\n\n**Why Rejected:**\n\nTools must separate by each part."
}
```

Actual before → after diff (base 573fd4cb):

```diff
diff --git a/docs/adr/ADR-SAG-0002.md b/docs/adr/ADR-SAG-0002.md
index 9d21fbf3..67bc142d 100644
--- a/docs/adr/ADR-SAG-0002.md
+++ b/docs/adr/ADR-SAG-0002.md
@@ -1,4 +1,4 @@
-# Decision: Session logs are JSONL first, then SQLite with server sync
+# Decision: Session logs load into SQLite
 
 **Status:** Approved  
 **Version:** 0.3.0  
@@ -9,7 +9,7 @@
 
 ---
 
-## ADR-SAG-0002: Session logs are JSONL first, then SQLite with server sync
+## ADR-SAG-0002: Session logs load into SQLite
 
 **Status:** Approved  
 
@@ -32,7 +32,7 @@ The owner builds tools that read session logs to tune consumer code, analysing 1
 
 **Problem Statement:**
 
-Session logs must be separable by repository, type of work and project, kept indefinitely, and storable long term on a server.
+Session logs must be separable by repository, type of work and project, kept indefinitely.
 
 ### Decision
 
@@ -40,75 +40,14 @@ Session logs load into a local SQLite database.
 
 **Key Principles:**
 
-- Every row describes itself, so it stays meaningful when moved or loaded.
 - Session logs are never rotated or deleted.
 
 ### Rationale
 
-JSONL is simple to write and to read with the owner's tools now. Self-describing rows load into SQLite without parsing paths, and SQLite gives indexed retrieval of a response by its question digest.
+SQLite gives indexed retrieval of a response by its question digest.
 
 ### Consequences
 
-**Positive:**
-
-- Path globs select a repository, role or project without opening files.
-
-**Negative:**
-
-- Until the SQLite stage, retrieving a response by digest needs a load of the JSONL rows.
+- Positive: a response is retrieved by its question digest through an indexed SQLite lookup.
 
 ### Alternatives Considered
-
-#### Alternative 1: One JSONL file per session
-
-**Description:**
-
-Write each session to its own file named by its ULID.
-
-**Pros:**
-
-- One writer per file.
-
-**Cons:**
-
-- A task of 40,000 sessions creates 40,000 files.
-
-**Why Rejected:**
-
-Tasks create tens of thousands of single-query sessions.
-
-#### Alternative 2: One JSONL file per run
-
-**Description:**
-
-Write each caller run to its own file.
-
-**Pros:**
-
-- Files never grow across runs.
-
-**Cons:**
-
-- Thousands of runs leave thousands of files in one folder.
-
-**Why Rejected:**
-
-Too many files; a project's sessions belong together.
-
-#### Alternative 3: Encode repo, project and role in one hyphenated name
-
-**Description:**
-
-Name logs `<repo>-<project>-<agent_role>`.
-
-**Pros:**
-
-- Short names.
-
-**Cons:**
-
-- Repository names contain hyphens, so the parts cannot be recovered from the name.
-
-**Why Rejected:**
-
-Tools must separate by each part.
\ No newline at end of file
```

## ADR-SAG-0004 — docs/adr/ADR-SAG-0004.md

Panel 6 (approved):

```json
{
  "record": "ADR-SAG-0004",
  "before": "Errors are discriminated unions: every call returns `Result<T, E>`, and `E` carries the error info: at least an id and a message. A layer that changes an error keeps the lower error's id and message (REQ-SAG-0002). ",
  "keeps": "Every public API MUST return a discriminated union of success and error."
}
```

Actual before → after diff (base 573fd4cb):

```diff
diff --git a/docs/adr/ADR-SAG-0004.md b/docs/adr/ADR-SAG-0004.md
index fafddce4..ceee49f1 100644
--- a/docs/adr/ADR-SAG-0004.md
+++ b/docs/adr/ADR-SAG-0004.md
@@ -51,7 +51,7 @@ A crate depends only on crates in lower layers. Inside layer 1 a crate depends o
 | `sc-agent-log` | `sc-agent-schema`, `sc-agent-types`, `sc-agent-config`, `sc-agent-sqlite` |
 | `sc-agent-http` | `sc-agent-types` |
 
-`sitr` on `sc-treesitter` is a separate stack. Behaviour shared by crates in one layer is placed in a lower layer. A difference between them stays in the higher layer. A provider, a model and a URL are data: adding one changes configuration and no Rust code. Errors are discriminated unions: every call returns `Result<T, E>`, and `E` carries the error info: at least an id and a message. A layer that changes an error keeps the lower error's id and message (REQ-SAG-0002). An error may carry more fields.
+`sitr` on `sc-treesitter` is a separate stack. Behaviour shared by crates in one layer is placed in a lower layer. A difference between them stays in the higher layer. A provider, a model and a URL are data: adding one changes configuration and no Rust code. An error may carry more fields.
 
 **Key Principles:**
 
```

## ADR-SAG-0019 — docs/adr/ADR-SAG-0019.md

Panel 11 (approved):

```json
{
  "record": "ADR-SAG-0019",
  "before": "The wheel is the one consumer boundary. Decision numbers are stable; there is no decision 3.\n\n1. **The wheel is the consumer boundary.** Every consumer concern except prompt authoring and result interpretation belongs in sc-decidr: model selection, API keys (environment, repo-root `.env`, OS keyring), session logging, the general Logger, errors with a stored category (decisions 2, 5 and 6), limits and cancellation (decisions 7 and 14) and position-tagged batch results (decision 8). Session logging is always on, tagged with `project` and `agent_role`, written by sc-agent's session sink (ADR-SAG-0021); a cache hit writes no row and one link record (REQ-SAG-0005, REQ-SAG-0703). All Jev queries and responses therefore take one path.\n\n   **The integration artifact is a generated module** (REQ-SAG-0018), rendered by each consumer from the sc-compose template `sc_agent/templates/consumer.py.j2`; the wheel moves to maturin's mixed layout and `import sc_agent` is unchanged.\n\n   - The template covers the decision call, model pass-through, logging wiring, cancellation and the error-to-category-to-code mapping.\n   - model selectors are Run arguments.\n   - A result line holds only the generic result fields; session data stays in the session row. The module reads session rows only through `sc_agent.session_rows`, finding a run's queries through its link records or the session_ids in its result lines.\n   - Python results are typed values, not dicts.\n   - sc-compose is an external render tool, not a wheel dependency; the template's front matter declares its sc-compose minimum (`requires.cli`), declared, not enforced.\n\n   **The lower-level API stays the contract.** `Run` (with `send` and `send_batch`), `session_rows`, `provider_keys`, `TYPESAFE`, `digest`, `logger`, `log`, `flush` and `sc_agent.sitr` are public, and the generated code uses only them and the standard library.\n\n2. **Typed fields: `attempts` and `category`.** An error value carries at least `id`, `message` and `action`, plus `attempts` (sends made, the first included) and `category` (decision 6) when they apply; unset fields are not written (REQ-SAG-0016).\n\n5. **Python errors.** (REQ-SAG-0002, REQ-SAG-0016).\n\n6. **The category is stored when the error is built.** The categories are `busy`, `quota`, `auth`, `network`, `response_invalid`, `validation`, `cancelled`, `config`, `log` and `other`. Every error stores its category, which Python reads from the `category` field (REQ-SAG-0017). Retryable means worth resubmitting as a new call later, after the wheel's own resends have run out; it is true for `busy` and `network` only, and a consumer that resubmits waits first rather than wrapping the wheel in an immediate retry loop.\n\n7. **Per-run limits: `timeout_secs` and `workers`.** A Run takes an optional timeout and worker count, for that Run's calls only (`--timeout-secs` and `--workers` on the CLI); `None` means the configured value, and every send, resends included, gets the full timeout. The timeout defaults to 120 s; REQ-SAG-0702 holds the rules.\n\n8. **`send_batch` returns one result per request, each with its input position**, while `on_result` still receives each line as it finishes (REQ-SAG-0702).\n\n11. **sitr is an optional, separate section of the consumer template.** It uses `sc_agent.sitr` only (ADR-SAG-0005, ADR-SAG-0021) and is kept separate from the decision call: extraction runs outside the decision path, and its output feeds the consumer's prompt authoring. In this phase one offline test shows extraction output reaching a dry-run request.\n\n14. **A run is a context object.** `sc_agent.Run(tool=, tool_version=, cache=, ...)` is created once per tool command and closed when its calls are done (`with sc_agent.Run(...) as run:`); creating it mints the run's ULID `run_id` in Rust (as are `session_id` ULIDs), readable as `run.run_id`.",
  "after": "The wheel is the one consumer boundary. Decision numbers are stable; there is no decision 3.\n\n1. **The wheel is the consumer boundary.** Every consumer concern except prompt authoring and result interpretation belongs in sc-decidr: model selection, API keys (environment, repo-root `.env`, OS keyring), session logging, the general Logger, errors with a stored category (decisions 2, 5 and 6), limits and cancellation (decisions 7 and 14) and position-tagged batch results (decision 8). Session logging is always on, tagged with `project` and `agent_role`, written by sc-agent's session sink (ADR-SAG-0021). All Jev queries and responses therefore take one path.\n\n   **The integration artifact is a generated module** (REQ-SAG-0018), rendered by each consumer from the sc-compose template `sc_agent/templates/consumer.py.j2`; the wheel moves to maturin's mixed layout and `import sc_agent` is unchanged.\n\n   - The template covers the decision call, model pass-through, logging wiring, cancellation and the error-to-category-to-code mapping.\n   - model selectors are Run arguments.\n   - A result line holds only the generic result fields; session data stays in the session row. The module reads session rows only through `sc_agent.session_rows`.\n   - Python results are typed values, not dicts.\n   - sc-compose is an external render tool, not a wheel dependency; the template's front matter declares its sc-compose minimum (`requires.cli`), declared, not enforced.\n\n   **The lower-level API stays the contract.** `Run` (with `send` and `send_batch`), `session_rows`, `provider_keys`, `TYPESAFE`, `digest`, `logger`, `log`, `flush` and `sc_agent.sitr` are public, and the generated code uses only them and the standard library.\n\n2. **Typed fields: `attempts` and `category`.** An error value carries at least `id`, `message` and `action`, plus `attempts` (sends made, the first included) and `category` (decision 6) when they apply; unset fields are not written (REQ-SAG-0016).\n\n5. **Python errors.** (REQ-SAG-0002, REQ-SAG-0016).\n\n6. **The category is stored when the error is built.** The categories are `busy`, `quota`, `auth`, `network`, `response_invalid`, `validation`, `cancelled`, `config`, `log` and `other`. Every error stores its category, which Python reads from the `category` field (REQ-SAG-0017). Retryable means worth resubmitting as a new call later, after the wheel's own resends have run out; it is true for `busy` and `network` only, and a consumer that resubmits waits first rather than wrapping the wheel in an immediate retry loop.\n\n7. **Per-run limits: `timeout_secs` and `workers`.** A Run takes an optional timeout and worker count, for that Run's calls only (`--timeout-secs` and `--workers` on the CLI); `None` means the configured value, and every send, resends included, gets the full timeout. The timeout defaults to 120 s; REQ-SAG-0702 holds the rules.\n\n8. **`send_batch` returns one result per request, each with its input position**, while `on_result` still receives each line as it finishes (REQ-SAG-0702).\n\n11. **sitr is an optional, separate section of the consumer template.** It uses `sc_agent.sitr` only (ADR-SAG-0005, ADR-SAG-0021) and is kept separate from the decision call: extraction runs outside the decision path, and its output feeds the consumer's prompt authoring. In this phase one offline test shows extraction output reaching a dry-run request.\n\n14. **A run is a context object.** `sc_agent.Run(tool=, tool_version=, cache=, ...)` is created once per tool command and closed when its calls are done (`with sc_agent.Run(...) as run:`); creating it mints the run's ULID `run_id` in Rust (as are `session_id` ULIDs), readable as `run.run_id`."
}
```

Actual before → after diff (base 573fd4cb):

```diff
diff --git a/docs/adr/ADR-SAG-0019.md b/docs/adr/ADR-SAG-0019.md
index 72af5fa6..784d083d 100644
--- a/docs/adr/ADR-SAG-0019.md
+++ b/docs/adr/ADR-SAG-0019.md
@@ -50,13 +50,13 @@ The two existing consumers each rebuilt the wheel boundary, and the copies diver
 
 The wheel is the one consumer boundary. Decision numbers are stable; there is no decision 3.
 
-1. **The wheel is the consumer boundary.** Every consumer concern except prompt authoring and result interpretation belongs in sc-decidr: model selection, API keys (environment, repo-root `.env`, OS keyring), session logging, the general Logger, errors with a stored category (decisions 2, 5 and 6), limits and cancellation (decisions 7 and 14) and position-tagged batch results (decision 8). Session logging is always on, tagged with `project` and `agent_role`, written by sc-agent's session sink (ADR-SAG-0021); a cache hit writes no row and one link record (REQ-SAG-0005, REQ-SAG-0703). All Jev queries and responses therefore take one path.
+1. **The wheel is the consumer boundary.** Every consumer concern except prompt authoring and result interpretation belongs in sc-decidr: model selection, API keys (environment, repo-root `.env`, OS keyring), session logging, the general Logger, errors with a stored category (decisions 2, 5 and 6), limits and cancellation (decisions 7 and 14) and position-tagged batch results (decision 8). Session logging is always on, tagged with `project` and `agent_role`, written by sc-agent's session sink (ADR-SAG-0021). All Jev queries and responses therefore take one path.
 
    **The integration artifact is a generated module** (REQ-SAG-0018), rendered by each consumer from the sc-compose template `sc_agent/templates/consumer.py.j2`; the wheel moves to maturin's mixed layout and `import sc_agent` is unchanged.
 
    - The template covers the decision call, model pass-through, logging wiring, cancellation and the error-to-category-to-code mapping.
    - model selectors are Run arguments.
-   - A result line holds only the generic result fields; session data stays in the session row. The module reads session rows only through `sc_agent.session_rows`, finding a run's queries through its link records or the session_ids in its result lines.
+   - A result line holds only the generic result fields; session data stays in the session row. The module reads session rows only through `sc_agent.session_rows`.
    - Python results are typed values, not dicts.
    - sc-compose is an external render tool, not a wheel dependency; the template's front matter declares its sc-compose minimum (`requires.cli`), declared, not enforced.
 
```

## ADR-SAG-0021 — docs/adr/ADR-SAG-0021.md

Panel 7 (approved):

```json
{
  "record": "ADR-SAG-0021",
  "before": "With no Logger injected, sc-agent uses the default sc-observability Logger (REQ-SAG-0003). ",
  "keeps": "With no Logger injected, each CLI MUST write its general log to `~/.sc-agent/logs/<cli>.log.jsonl`."
}
```

Panel 8 (approved):

```json
{
  "record": "ADR-SAG-0021",
  "before": "Libraries hold no logging policy: they take a Logger or use the default.",
  "keeps": "The Rust API MUST accept an injected general Logger."
}
```

Panel 9 (approved):

```json
{
  "record": "ADR-SAG-0021",
  "before": "**Session identity.**\n\n- `agent_role` is the agent or app making the request (REQ-SAG-0004).\n- `tool` and `tool_version` name the program that sent the query and its version: the generated client's name, or `decidr` (REQ-SAG-0004). They are carried by the Run the query is sent through (ADR-SAG-0019 decision 14).\n- `project` is the project/phase (REQ-SAG-0021). Usage, help and errors call it \"project/phase\"."
}
```

Panel 10 (approved):

```json
{
  "record": "ADR-SAG-0021",
  "before": "**Errors.** An error is logged once, in Rust, with the same id and fields whatever the harness, so the general logs can be searched with one set of terms. It is logged again only when an outer layer adds information that helps debugging. A failed `log.write` or `log.flush` returns the Logger's failure as an error value; nothing else handles it. A successful decision remains in its session row when general logging fails; the call returns the log error rather than that decision value."
}
```

Actual before → after diff (base 573fd4cb):

```diff
diff --git a/docs/adr/ADR-SAG-0021.md b/docs/adr/ADR-SAG-0021.md
index 930635fe..700436eb 100644
--- a/docs/adr/ADR-SAG-0021.md
+++ b/docs/adr/ADR-SAG-0021.md
@@ -42,7 +42,7 @@ Every general-log record of a process must reach one Logger that the process's e
 
 **The wheel exposes the crate's Logger.** Python may write its own records to it and gives it to the Run of its sc-decidr calls; Rust receives its own Logger object back, so no record crosses a bridge and the process has one queue.
 
-**Defaults.** With no Logger injected, sc-agent uses the default sc-observability Logger (REQ-SAG-0003). Every decision and sitr call is logged.
+**Defaults.** Every decision and sitr call is logged.
 
 **Session log.** The session log is always on and is not configurable. No Logger sits between sc-agent and the session sink, and the session sink never receives a general-log record. Callers inject no session Logger and cannot replace the session sink.
 
@@ -57,14 +57,6 @@ Every general-log record of a process must reach one Logger that the process's e
 
 A wheel is not an entry point and has no row: it writes to the Logger its caller injects. Every entry point has a row and every cell is filled. The table is updated when an entry point is added.
 
-**Session identity.**
-
-- `agent_role` is the agent or app making the request (REQ-SAG-0004).
-- `tool` and `tool_version` name the program that sent the query and its version: the generated client's name, or `decidr` (REQ-SAG-0004). They are carried by the Run the query is sent through (ADR-SAG-0019 decision 14).
-- `project` is the project/phase (REQ-SAG-0021). Usage, help and errors call it "project/phase".
-
-**Errors.** An error is logged once, in Rust, with the same id and fields whatever the harness, so the general logs can be searched with one set of terms. It is logged again only when an outer layer adds information that helps debugging. A failed `log.write` or `log.flush` returns the Logger's failure as an error value; nothing else handles it. A successful decision remains in its session row when general logging fails; the call returns the log error rather than that decision value.
-
 **Key Principles:**
 
 - One process, one general Logger, one queue, owned by the entry point; session rows and link records go through sc-agent's session sink, never the general Logger.
@@ -79,7 +71,6 @@ The entry point is the only code that knows the process's lifetime, so it is the
 
 **Positive:**
 
-- Libraries hold no logging policy: they take a Logger or use the default.
 - `sessions/<repo>/<agent_role>/<project>/` selects one agent's work in one phase with a path glob.
 
 **Negative:**
```

## REQ-SAG-0003 — docs/requirements/REQ-SAG-0003.md

Panel 12 (approved):

```json
{
  "record": "REQ-SAG-0003",
  "before": "A link record ties one run to one session (REQ-SAG-0005). A run log is the file of link records that sits beside a session log in the same directory."
}
```

Panel 12 (approved):

```json
{
  "record": "REQ-SAG-0003",
  "before": "The default session files are the session files REQ-SAG-0005 names for an agent role."
}
```

Panel 12 (approved):

```json
{
  "record": "REQ-SAG-0003",
  "before": "The client's logs are the general log the client Logger writes and the default session files.",
  "after": "The client's logs are the general log the client Logger writes."
}
```

Panel 12 (approved):

```json
{
  "record": "REQ-SAG-0003",
  "before": "A CLI run of decidr with `DECIDR_LOG_ROOT` set to `<dir>` writes its session log under `<dir>/sessions/`."
}
```

Panel 12 (approved):

```json
{
  "record": "REQ-SAG-0003",
  "before": "A CLI run of decidr with nothing configured writes its session log under `~/.sc-agent/sessions/`."
}
```

Panel 12 (approved):

```json
{
  "record": "REQ-SAG-0003",
  "before": "A Rust unit test shows a run log older than the sc-observability retention age is still present after a new session."
}
```

Panel 12 (approved):

```json
{
  "record": "REQ-SAG-0003",
  "before": "A Rust unit test shows a run log's earlier lines are unchanged after decidr runs a new session."
}
```

Panel 12 (approved):

```json
{
  "record": "REQ-SAG-0003",
  "before": "A Rust unit test shows a run log past the sc-observability rotation size has no rotated copy after a new session."
}
```

Panel 12 (approved):

```json
{
  "record": "REQ-SAG-0003",
  "before": "Link records are append-only and immutable, so the run log is kept the same way."
}
```

Panel 13 (approved):

```json
{
  "record": "REQ-SAG-0003",
  "before": "To remove a log is to rotate, prune or delete it."
}
```

Panel 13 (approved):

```json
{
  "record": "REQ-SAG-0003",
  "before": "A Rust unit test shows a session log older than the sc-observability retention age is still present after a new session."
}
```

Panel 13 (approved):

```json
{
  "record": "REQ-SAG-0003",
  "before": "A Rust unit test shows a session log is unchanged and present after decidr runs a new session."
}
```

Panel 13 (approved):

```json
{
  "record": "REQ-SAG-0003",
  "before": "A Rust unit test shows a session log past the sc-observability rotation size has no rotated copy after a new session."
}
```

Panel 13 (approved):

```json
{
  "record": "REQ-SAG-0003",
  "before": "Session logs are the long-term record used to analyse tens of thousands of decisions, so losing any of them loses data."
}
```

Actual before → after diff (base 573fd4cb):

```diff
diff --git a/docs/requirements/REQ-SAG-0003.md b/docs/requirements/REQ-SAG-0003.md
index 76cbd591..35f4e824 100644
--- a/docs/requirements/REQ-SAG-0003.md
+++ b/docs/requirements/REQ-SAG-0003.md
@@ -14,7 +14,7 @@
 
 ### Requirement Statement
 
-Definitions: sc-agent is the crates and CLIs of this repository. A CLI is one of the command-line programs decidr or sitr; `<cli>` is its name in lower case and `<CLI>` in upper case. A Logger is an sc-observability logger that a caller passes to a CLI's library entry point. The general log is the diagnostic log of one entry point (ADR-SAG-0021); decidr's is `decidr.log.jsonl` and sitr's is `sitr.log.jsonl`. A session log is the record of every session; a session is one model request with its own ULID `session_id`, and every send of that request, including busy resends, belongs to it. A link record ties one run to one session (REQ-SAG-0005). A run log is the file of link records that sits beside a session log in the same directory. To remove a log is to rotate, prune or delete it. The generated client is the Python module a consumer renders from the sc-decidr wheel's sc-compose template (REQ-SAG-0018). The client name is the consumer's product name, a constant in the generated client, and equals its `agent_role` (REQ-SAG-0004), such as `plan-anchor` or `judge-jev`. The client Logger is the Logger the generated client obtains from the wheel under the client name (REQ-SAG-0008). `<CLIENT>_LOG_ROOT` is the environment variable named by the client name uppercased with hyphens replaced by underscores. The default session files are the session files REQ-SAG-0005 names for an agent role. The client's logs are the general log the client Logger writes and the default session files.
+Definitions: sc-agent is the crates and CLIs of this repository. A CLI is one of the command-line programs decidr or sitr; `<cli>` is its name in lower case and `<CLI>` in upper case. A Logger is an sc-observability logger that a caller passes to a CLI's library entry point. The general log is the diagnostic log of one entry point (ADR-SAG-0021); decidr's is `decidr.log.jsonl` and sitr's is `sitr.log.jsonl`. A session log is the record of every session; a session is one model request with its own ULID `session_id`, and every send of that request, including busy resends, belongs to it. The generated client is the Python module a consumer renders from the sc-decidr wheel's sc-compose template (REQ-SAG-0018). The client name is the consumer's product name, a constant in the generated client, and equals its `agent_role` (REQ-SAG-0004), such as `plan-anchor` or `judge-jev`. The client Logger is the Logger the generated client obtains from the wheel under the client name (REQ-SAG-0008). `<CLIENT>_LOG_ROOT` is the environment variable named by the client name uppercased with hyphens replaced by underscores. The client's logs are the general log the client Logger writes.
 
 **MUST statements:**
 
@@ -24,10 +24,9 @@ Definitions: sc-agent is the crates and CLIs of this repository. A CLI is one of
 
 **MUST NOT statements:**
 
-
 ### Rationale
 
-Session logs are the long-term record used to analyse tens of thousands of decisions, so losing any of them loses data. Link records are append-only and immutable, so the run log is kept the same way.
+Fixed default log paths let any tool find a CLI's general log without configuration.
 
 ### Success Criteria
 
@@ -36,17 +35,8 @@ Session logs are the long-term record used to analyse tens of thousands of decis
 - [ ] A CLI run of decidr with nothing configured writes `~/.sc-agent/logs/decidr.log.jsonl`.
 - [ ] A CLI run of sitr with nothing configured writes `~/.sc-agent/logs/sitr.log.jsonl`.
 - [ ] A CLI run of decidr with `DECIDR_LOG_ROOT` set to `<dir>` writes `<dir>/logs/decidr.log.jsonl`.
-- [ ] A CLI run of decidr with `DECIDR_LOG_ROOT` set to `<dir>` writes its session log under `<dir>/sessions/`.
 - [ ] A unit test sets `<CLIENT>_LOG_ROOT` to a test folder, makes one sc-decidr call, and finds the general log and session rows under that folder and nothing under `~/.sc-agent/`.
-- [ ] A CLI run of decidr with nothing configured writes its session log under `~/.sc-agent/sessions/`.
-- [ ] A Rust unit test shows a session log older than the sc-observability retention age is still present after a new session.
-- [ ] A Rust unit test shows a run log older than the sc-observability retention age is still present after a new session.
 - [ ] Inspection of `rg -n 'rotat|prune|retention' crates/` shows no code that removes a general log.
-- [ ] A Rust unit test shows a session log is unchanged and present after decidr runs a new session.
-- [ ] A Rust unit test shows a run log's earlier lines are unchanged after decidr runs a new session.
-- [ ] A Rust unit test shows a session log past the sc-observability rotation size has no rotated copy after a new session.
-- [ ] A Rust unit test shows a run log past the sc-observability rotation size has no rotated copy after a new session.
-
 ### Dependencies
 
 **Related:**
```

## REQ-SAG-0005 — docs/requirements/REQ-SAG-0005.md

Panel 1 (changed):

```json
{
  "record": "REQ-SAG-0005",
  "before": "A query's session log is the JSONL file `sessions.jsonl`, and its run log is the JSONL file `runs.jsonl` in the same directory.",
  "after": "A query's session log is the session rows in the repository's SQLite database, and its run log is the JSONL file `runs.jsonl`.",
  "reword_justification": "The session-log definition cannot be fixed by deletion alone: both statements say 'the query's session log' and 'a session row', so deleting the definitions would leave those terms undefined. 'The JSONL file `sessions.jsonl`' becomes 'the session rows in the repository's SQLite database' (ANC-023). 'The one line of a session log that records' becomes 'the record of' because a row is no longer one line and ANC-027 splits request and reply into separate rows."
}
```

Panel 1 (changed):

```json
{
  "record": "REQ-SAG-0005",
  "before": "A session row is the one line of a session log that records one query whose model call succeeded and its result.",
  "after": "A session row is the record of one query whose model call succeeded and its result.",
  "reword_justification": "The session-log definition cannot be fixed by deletion alone: both statements say 'the query's session log' and 'a session row', so deleting the definitions would leave those terms undefined. 'The JSONL file `sessions.jsonl`' becomes 'the session rows in the repository's SQLite database' (ANC-023). 'The one line of a session log that records' becomes 'the record of' because a row is no longer one line and ANC-027 splits request and reply into separate rows."
}
```

Panel 1 (changed):

```json
{
  "record": "REQ-SAG-0005",
  "before": "Every line of the `sessions.jsonl` that three sends write parses as one JSON object."
}
```

Panel 1 (changed):

```json
{
  "record": "REQ-SAG-0005",
  "before": "Three sends with `repo` `github.com/randlee/sc-agent`, `agent_role` `rust-developer` and `project` `phase-b` add three rows to one `sessions.jsonl`.",
  "after": "Three sends with `repo` `github.com/randlee/sc-agent`, `agent_role` `rust-developer` and `project` `phase-b` add three rows.",
  "reword_justification": "The session-log definition cannot be fixed by deletion alone: both statements say 'the query's session log' and 'a session row', so deleting the definitions would leave those terms undefined. 'The JSONL file `sessions.jsonl`' becomes 'the session rows in the repository's SQLite database' (ANC-023). 'The one line of a session log that records' becomes 'the record of' because a row is no longer one line and ANC-027 splits request and reply into separate rows."
}
```

Panel 1 (changed):

```json
{
  "record": "REQ-SAG-0005",
  "before": "One Python `sc_agent.send` adds one row to a `sessions.jsonl` under `<log_root>/sessions/`.",
  "after": "One Python `sc_agent.send` adds one row.",
  "reword_justification": "The session-log definition cannot be fixed by deletion alone: both statements say 'the query's session log' and 'a session row', so deleting the definitions would leave those terms undefined. 'The JSONL file `sessions.jsonl`' becomes 'the session rows in the repository's SQLite database' (ANC-023). 'The one line of a session log that records' becomes 'the record of' because a row is no longer one line and ANC-027 splits request and reply into separate rows."
}
```

Panel 1 (changed):

```json
{
  "record": "REQ-SAG-0005",
  "before": "A `decidr` CLI send with `repo` `github.com/randlee/sc-agent`, `agent_role` `rust-developer` and `project` `phase-b` adds one row to `sessions.jsonl`.",
  "after": "A `decidr` CLI send with `repo` `github.com/randlee/sc-agent`, `agent_role` `rust-developer` and `project` `phase-b` adds one row.",
  "reword_justification": "The session-log definition cannot be fixed by deletion alone: both statements say 'the query's session log' and 'a session row', so deleting the definitions would leave those terms undefined. 'The JSONL file `sessions.jsonl`' becomes 'the session rows in the repository's SQLite database' (ANC-023). 'The one line of a session log that records' becomes 'the record of' because a row is no longer one line and ANC-027 splits request and reply into separate rows."
}
```

Panel 1 (changed):

```json
{
  "record": "REQ-SAG-0005",
  "before": "A send that fails with a 401 adds no row to `sessions.jsonl`.",
  "after": "A send that fails with a 401 adds no row.",
  "reword_justification": "The session-log definition cannot be fixed by deletion alone: both statements say 'the query's session log' and 'a session row', so deleting the definitions would leave those terms undefined. 'The JSONL file `sessions.jsonl`' becomes 'the session rows in the repository's SQLite database' (ANC-023). 'The one line of a session log that records' becomes 'the record of' because a row is no longer one line and ANC-027 splits request and reply into separate rows."
}
```

Panel 1 (changed):

```json
{
  "record": "REQ-SAG-0005",
  "before": "A batch of 3 through a Run adds 3 link records to `runs.jsonl` in the same directory.",
  "after": "A batch of 3 through a Run adds 3 link records to `runs.jsonl`.",
  "reword_justification": "The session-log definition cannot be fixed by deletion alone: both statements say 'the query's session log' and 'a session row', so deleting the definitions would leave those terms undefined. 'The JSONL file `sessions.jsonl`' becomes 'the session rows in the repository's SQLite database' (ANC-023). 'The one line of a session log that records' becomes 'the record of' because a row is no longer one line and ANC-027 splits request and reply into separate rows."
}
```

Actual before → after diff (base 573fd4cb):

```diff
diff --git a/docs/requirements/REQ-SAG-0005.md b/docs/requirements/REQ-SAG-0005.md
index f1b258b5..dbf415ab 100644
--- a/docs/requirements/REQ-SAG-0005.md
+++ b/docs/requirements/REQ-SAG-0005.md
@@ -14,7 +14,7 @@
 
 ### Requirement Statement
 
-Definitions: JSON is JavaScript Object Notation (RFC 8259). JSONL is newline-delimited JSON: one JSON object per line. A query is one decision request sent through `send`, or one request of a `send_batch` call. A query's session log is the JSONL file `sessions.jsonl`, and its run log is the JSONL file `runs.jsonl` in the same directory. A session row is the one line of a session log that records one query whose model call succeeded and its result. A failed call is one that ends in an error (auth, busy, quota, network or cancel). A Run is the context object through which every query is sent (ADR-SAG-0019 decision 14). A link record is the one line of a run log that ties a Run to the session row that answered one of its queries.
+Definitions: JSON is JavaScript Object Notation (RFC 8259). JSONL is newline-delimited JSON: one JSON object per line. A query is one decision request sent through `send`, or one request of a `send_batch` call. A query's session log is the session rows in the repository's SQLite database. A session row is the record of one query whose model call succeeded and its result. A failed call is one that ends in an error (auth, busy, quota, network or cancel). A Run is the context object through which every query is sent (ADR-SAG-0019 decision 14). A link record is the one line of a run log that ties a Run to the session row that answered one of its queries.
 
 **MUST statements:**
 
@@ -32,13 +32,12 @@ Every successfully answered query from every tool lands in the session log, whil
 
 **Acceptance Criteria:**
 
-- [ ] Every line of the `sessions.jsonl` that three sends write parses as one JSON object.
-- [ ] Three sends with `repo` `github.com/randlee/sc-agent`, `agent_role` `rust-developer` and `project` `phase-b` add three rows to one `sessions.jsonl`.
-- [ ] One Python `sc_agent.send` adds one row to a `sessions.jsonl` under `<log_root>/sessions/`.
-- [ ] A `decidr` CLI send with `repo` `github.com/randlee/sc-agent`, `agent_role` `rust-developer` and `project` `phase-b` adds one row to `sessions.jsonl`.
+- [ ] Three sends with `repo` `github.com/randlee/sc-agent`, `agent_role` `rust-developer` and `project` `phase-b` add three rows.
+- [ ] One Python `sc_agent.send` adds one row.
+- [ ] A `decidr` CLI send with `repo` `github.com/randlee/sc-agent`, `agent_role` `rust-developer` and `project` `phase-b` adds one row.
 - [ ] A query sent four times after three busy responses adds one row.
-- [ ] A send that fails with a 401 adds no row to `sessions.jsonl`.
-- [ ] A batch of 3 through a Run adds 3 link records to `runs.jsonl` in the same directory.
+- [ ] A send that fails with a 401 adds no row.
+- [ ] A batch of 3 through a Run adds 3 link records to `runs.jsonl`.
 
 ### Dependencies
 
```

## REQ-SAG-0008 — docs/requirements/REQ-SAG-0008.md

Panel 14 (approved):

```json
{
  "record": "REQ-SAG-0008",
  "before": "The linked crate is the sc-observability Rust crate compiled into the wheel."
}
```

Panel 14 (approved):

```json
{
  "record": "REQ-SAG-0008",
  "before": "Install check: in a fresh virtual environment, `pip install sc-decidr` installs no `sc-observability` package."
}
```

Actual before → after diff (base 573fd4cb):

```diff
diff --git a/docs/requirements/REQ-SAG-0008.md b/docs/requirements/REQ-SAG-0008.md
index d650ea2f..34ece764 100644
--- a/docs/requirements/REQ-SAG-0008.md
+++ b/docs/requirements/REQ-SAG-0008.md
@@ -14,7 +14,7 @@
 
 ### Requirement Statement
 
-Definitions: A Logger is an sc-observability crate `Logger`. The linked crate is the sc-observability Rust crate compiled into the wheel. The general logger writes the general log. Injecting a Logger means the caller passes in the Logger sc-agent uses. The wheel is the sc-decidr Python package, which holds the decidr and sitr Python APIs (ADR-SAG-0021).
+Definitions: A Logger is an sc-observability crate `Logger`. The general logger writes the general log. Injecting a Logger means the caller passes in the Logger sc-agent uses. The wheel is the sc-decidr Python package, which holds the decidr and sitr Python APIs (ADR-SAG-0021).
 
 **MUST statements:**
 
@@ -22,7 +22,6 @@ Definitions: A Logger is an sc-observability crate `Logger`. The linked crate is
 
 **MUST NOT statements:**
 
-
 ### Rationale
 
 The wheel already links the sc-observability crate, so it hands that crate's Logger to Python and receives the same object back: one Logger, one queue, no bridge.
@@ -33,8 +32,6 @@ The wheel already links the sc-observability crate, so it hands that crate's Log
 
 - [ ] Unit test: a Rust caller injects a general Logger with a test sink and finds every general-log record of the call in that sink.
 - [ ] Python test: a program obtains a Logger named `t` from the wheel, writes one record, and finds its record in `~/.sc-agent/logs/t.log.jsonl`.
-- [ ] Install check: in a fresh virtual environment, `pip install sc-decidr` installs no `sc-observability` package.
-
 ### Dependencies
 
 **Related:**
```

## REQ-SAG-0011 — docs/requirements/REQ-SAG-0011.md

Panel 2 (approved):

```json
{
  "record": "REQ-SAG-0011",
  "before": "The session log is the JSONL file `sessions.jsonl` that holds one row for each request sent to a model (REQ-SAG-0005).",
  "after": "The session log is the session rows in the repository's SQLite database, one for each request sent to a model (REQ-SAG-0005).",
  "reword_justification": "The definition cannot be deleted: the rationale and four acceptance criteria use 'the session log'. 'The JSONL file `sessions.jsonl` that holds' becomes 'the session rows in the repository's SQLite database,' to match ANC-023. The rest of the sentence is unchanged."
}
```

Actual before → after diff (base 573fd4cb):

```diff
diff --git a/docs/requirements/REQ-SAG-0011.md b/docs/requirements/REQ-SAG-0011.md
index d3b9e5cd..7d6b9ad5 100644
--- a/docs/requirements/REQ-SAG-0011.md
+++ b/docs/requirements/REQ-SAG-0011.md
@@ -14,7 +14,7 @@
 
 ### Requirement Statement
 
-Definitions: `decidr` is the decision CLI, and `sc-agent-py` is the Python wheel that holds the decidr API. An interrupt is Ctrl-C, SIGINT or SIGTERM delivered to `decidr`, or a `KeyboardInterrupt` raised in Python while `sc-agent-py` is running. The session log is the JSONL file `sessions.jsonl` that holds one row for each request sent to a model (REQ-SAG-0005). A batch is the set of requests sent by one `decidr` command or one `sc-agent-py` call. The Python call is the `sc-agent-py` call that sent the batch. An unfinished request is a request of the batch that has no result when the interrupt arrives. `decision.cancelled` is the error id given to a cancelled request.
+Definitions: `decidr` is the decision CLI, and `sc-agent-py` is the Python wheel that holds the decidr API. An interrupt is Ctrl-C, SIGINT or SIGTERM delivered to `decidr`, or a `KeyboardInterrupt` raised in Python while `sc-agent-py` is running. The session log is the session rows in the repository's SQLite database, one for each request sent to a model (REQ-SAG-0005). A batch is the set of requests sent by one `decidr` command or one `sc-agent-py` call. The Python call is the `sc-agent-py` call that sent the batch. An unfinished request is a request of the batch that has no result when the interrupt arrives. `decision.cancelled` is the error id given to a cancelled request.
 
 **MUST statements:**
 
@@ -49,4 +49,4 @@ An interrupted batch must leave a complete, readable session log and a clear fai
 **Related:**
 
 - REQ-SAG-0701
-- REQ-SAG-0005
\ No newline at end of file
+- REQ-SAG-0005
```

## REQ-SAG-0019 — docs/sc-agent-config/requirements/REQ-SAG-0019.md

Panel 16 (approved):

```json
{
  "record": "REQ-SAG-0019",
  "before": "A paid API is a remote model provider that requires an API key; its key is sent only to that provider's built-in base address."
}
```

Panel 16 (approved):

```json
{
  "record": "REQ-SAG-0019",
  "before": "Configuration may add model rows because built-in rows go stale; it may not redirect a paid API's key.",
  "after": "Configuration may add model rows because built-in rows go stale."
}
```

Panel 17 (approved):

```json
{
  "record": "REQ-SAG-0019",
  "before": "Unit test (paid API base address): a model entry whose `provider` is not a built-in provider fails the load with a typed error."
}
```

Actual before → after diff (base 573fd4cb):

```diff
diff --git a/docs/sc-agent-config/requirements/REQ-SAG-0019.md b/docs/sc-agent-config/requirements/REQ-SAG-0019.md
index f976f541..fc0a203d 100644
--- a/docs/sc-agent-config/requirements/REQ-SAG-0019.md
+++ b/docs/sc-agent-config/requirements/REQ-SAG-0019.md
@@ -14,7 +14,7 @@
 
 ### Requirement Statement
 
-Definitions: A CLI is an sc-agent command-line program that reads configuration, such as `decidr`; `<cli>` is its program name. `sitr` reads no configuration. The shared file is `sc-agent.json`. A CLI file is `<cli>.json` or its optional override file `<cli>.local.json`. The global folder is `~/.sc-agent/`, the user's home directory joined with `.sc-agent` on every platform, relocated to the folder named by `SC_AGENT_HOME` when that variable is nonempty. An explicit `--config-dir` (or wheel `config_dir`) takes precedence over that variable. `<worktree>` is the root of the git work tree containing the folder the CLI runs in. The local folder is `<worktree>/.sc/sc-agent/`. A layer is one source of a setting's value. The local-folder layers are layers 3, 4 and 5. A typed error is an error value (REQ-SAG-0016). The key path is the dotted path of a configuration key within its file, such as `laya.port`. The shared settings are the defaults for configuration-reading CLIs that `sc-agent.json` holds. A model request is a request that asks a model for a reply, as `decidr send` does. The settings table has one row per setting and the columns `path`, `value` and `source`. The source of a value is the layer it comes from, shown as the flag, the environment variable name, the file path or `default`. A missing-setting error is a typed error that names the setting and every layer that can set it. A local endpoint is a keyless provider that runs a local model, such as laya and decider; its address is its host and port. A paid API is a remote model provider that requires an API key; its key is sent only to that provider's built-in base address. The failure location of a load error is the file path and the key path. A model entry is the configuration object `models.<alias>`; it adds a model row named `<alias>`.
+Definitions: A CLI is an sc-agent command-line program that reads configuration, such as `decidr`; `<cli>` is its program name. `sitr` reads no configuration. The shared file is `sc-agent.json`. A CLI file is `<cli>.json` or its optional override file `<cli>.local.json`. The global folder is `~/.sc-agent/`, the user's home directory joined with `.sc-agent` on every platform, relocated to the folder named by `SC_AGENT_HOME` when that variable is nonempty. An explicit `--config-dir` (or wheel `config_dir`) takes precedence over that variable. `<worktree>` is the root of the git work tree containing the folder the CLI runs in. The local folder is `<worktree>/.sc/sc-agent/`. A layer is one source of a setting's value. The local-folder layers are layers 3, 4 and 5. A typed error is an error value (REQ-SAG-0016). The key path is the dotted path of a configuration key within its file, such as `laya.port`. The shared settings are the defaults for configuration-reading CLIs that `sc-agent.json` holds. A model request is a request that asks a model for a reply, as `decidr send` does. The settings table has one row per setting and the columns `path`, `value` and `source`. The source of a value is the layer it comes from, shown as the flag, the environment variable name, the file path or `default`. A missing-setting error is a typed error that names the setting and every layer that can set it. A local endpoint is a keyless provider that runs a local model, such as laya and decider; its address is its host and port. The failure location of a load error is the file path and the key path. A model entry is the configuration object `models.<alias>`; it adds a model row named `<alias>`.
 
 **MUST statements:**
 
@@ -41,7 +41,7 @@ Definitions: A CLI is an sc-agent command-line program that reads configuration,
 
 ### Rationale
 
-One file per CLI lets a CLI be added without changing another CLI's file. The shared file holds shared defaults that a CLI file may override. The local folder lets worktrees of one repository hold different settings, such as different phases, and keeps sc files under `.sc/`. A settable local endpoint host lets a local model run on another computer. Configuration may add model rows because built-in rows go stale; it may not redirect a paid API's key.
+One file per CLI lets a CLI be added without changing another CLI's file. The shared file holds shared defaults that a CLI file may override. The local folder lets worktrees of one repository hold different settings, such as different phases, and keeps sc files under `.sc/`. A settable local endpoint host lets a local model run on another computer. Configuration may add model rows because built-in rows go stale.
 
 Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.
 
@@ -65,7 +65,6 @@ Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.
 - [ ] Unit test (doctor offline): `decidr doctor` run through its Rust entry point with a provider stub that fails on any request completes without calling the stub.
 - [ ] Unit test (doctor no write): `decidr doctor` run in an empty temporary home and work tree leaves both directory listings unchanged.
 - [ ] Unit test (model entry): with `"models": {"luna": {"provider": "nous", "id": "openai/gpt-6.1-luna", "released": "2026-11-20"}}` in the global `sc-agent.json`, the model table has a `luna` row with id `openai/gpt-6.1-luna` and provider `nous`.
-- [ ] Unit test (paid API base address): a model entry whose `provider` is not a built-in provider fails the load with a typed error.
 - [ ] Unit test (local endpoint): with `laya.host` set to another computer's address in the global `sc-agent.json`, the resolved laya endpoint uses that host.
 - [ ] Unit test (cache default): with no `cache` set in any layer, the resolved `cache` setting is `true`.
 
```

## REQ-SAG-0102 — docs/sc-agent-config/requirements/REQ-SAG-0102.md

Panel 18 (approved):

```json
{
  "record": "REQ-SAG-0102",
  "before": "The built-in rows of the model table MUST be sorted by release date, newest first."
}
```

Panel 18 (approved):

```json
{
  "record": "REQ-SAG-0102",
  "before": "A full model id MUST select its row exactly."
}
```

Panel 18 (approved):

```json
{
  "record": "REQ-SAG-0102",
  "before": "Each built-in model MUST carry the model's published release date."
}
```

Actual before → after diff (base 573fd4cb):

```diff
diff --git a/docs/sc-agent-config/requirements/REQ-SAG-0102.md b/docs/sc-agent-config/requirements/REQ-SAG-0102.md
index 226e3127..ddaa44c9 100644
--- a/docs/sc-agent-config/requirements/REQ-SAG-0102.md
+++ b/docs/sc-agent-config/requirements/REQ-SAG-0102.md
@@ -18,14 +18,10 @@ Definitions: `sc-agent` is the program this record governs. The model table is t
 
 **MUST statements:**
 
-- The built-in rows of the model table MUST be sorted by release date, newest first.
 - A short name MUST resolve to its newest row in the model table, unless a configured model entry for that name overrides it (REQ-SAG-0019).
-- A full model id MUST select its row exactly.
-- Each built-in model MUST carry the model's published release date.
 
 **MUST NOT statements:**
 
-
 ### Rationale
 
 When a new model is released, short names such as `haiku`, `luna`, `opus` and `sol` must launch it immediately. Hard-coded rows go stale quickly, so configuration can add rows, and a configured row wins its short name (owner ruling 2026-11-25). When several providers serve the newest row, REQ-SAG-0103 orders them. Provider and model are values carried in typed data, not names to branch on.
@@ -46,4 +42,4 @@ Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.
 
 **Related:**
 
-- REQ-SAG-0103
\ No newline at end of file
+- REQ-SAG-0103
```

## REQ-SAG-0601 — docs/sc-agent-http/requirements/REQ-SAG-0601.md

Panel 21 (approved):

```json
{
  "record": "REQ-SAG-0601",
  "before": "A request that receives a busy response MUST be resent unchanged."
}
```

Panel 22 (changed):

```json
{
  "record": "REQ-SAG-0601",
  "before": "When an `HttpClient` receives a busy reply from a host, the `HttpClient` MUST set a not-before time shared by every send through that client to that host."
}
```

Panel 22 (changed):

```json
{
  "record": "REQ-SAG-0601",
  "before": "Every later send to the provider endpoint MUST wait until the endpoint's not-before time."
}
```

Panel 22 (changed):

```json
{
  "record": "REQ-SAG-0601",
  "before": "A held-off request MUST wait in the queue until its holdoff ends, and the wait MUST end at once when the request is cancelled."
}
```

Panel 22 (changed):

```json
{
  "record": "REQ-SAG-0601",
  "before": "When sends run out on busy replies, the error MUST say busy, with the send count."
}
```

Actual before → after diff (base 573fd4cb):

```diff
diff --git a/docs/sc-agent-http/requirements/REQ-SAG-0601.md b/docs/sc-agent-http/requirements/REQ-SAG-0601.md
index 714cd7fa..83aeedc5 100644
--- a/docs/sc-agent-http/requirements/REQ-SAG-0601.md
+++ b/docs/sc-agent-http/requirements/REQ-SAG-0601.md
@@ -20,10 +20,8 @@ Definitions: A busy response is a non-quota HTTP 429, 502 or 529. A send is one
 
 - Retry Overloaded, RateLimited, ServerError, Timeout and Network failures; never retry Authentication or quota failures.
 
-- A request that receives a busy response MUST be resent unchanged.
 - A request whose send has a network failure MUST be resent unchanged, counting toward the same maximum number of sends.
 - The maximum number of sends per request MUST be a configurable maximum, 5 by default.
-- When an `HttpClient` receives a busy reply from a host, the `HttpClient` MUST set a not-before time shared by every send through that client to that host.
 - Every later send to the provider endpoint MUST wait until the endpoint's not-before time.
 - When the provider gives a `Retry-After`, it MUST set the holdoff.
 - When the provider gives no `Retry-After`, the holdoffs MUST back off exponentially; this requirement does not fix their values.
@@ -32,7 +30,6 @@ Definitions: A busy response is a non-quota HTTP 429, 502 or 529. A send is one
 
 **MUST NOT statements:**
 
-
 ### Rationale
 
 Providers signal overload with busy responses and expect clients to back off. Holding off in the queue keeps workers free and lets cancellation take effect immediately.
```

## REQ-SAG-0018 — docs/sc-agent-py/requirements/REQ-SAG-0018.md

Panel 15 (approved):

```json
{
  "record": "REQ-SAG-0018",
  "before": "The consent gate is the consumer module's `allow_remote_judge` check before a decision call."
}
```

Panel 15 (approved):

```json
{
  "record": "REQ-SAG-0018",
  "before": "A loopback test finds consent asked for a TypeSafe Run and not asked for a `haiku` Run."
}
```

Actual before → after diff (base 573fd4cb):

```diff
diff --git a/docs/sc-agent-py/requirements/REQ-SAG-0018.md b/docs/sc-agent-py/requirements/REQ-SAG-0018.md
index b0c8bd36..d75c6cd0 100644
--- a/docs/sc-agent-py/requirements/REQ-SAG-0018.md
+++ b/docs/sc-agent-py/requirements/REQ-SAG-0018.md
@@ -21,7 +21,6 @@ Definitions (how the template is built: ADR-SAG-0019 decision 1):
 - The sc-decidr wheel is the Python wheel that ships the `sc_agent` package.
 - Prompt authoring is building the text sent to the model. Result processing is handling the returned results and decision trees. Consumer logic is prompt authoring together with result processing.
 - A decision call is a Run's `send` or `send_batch`.
-- The consent gate is the consumer module's `allow_remote_judge` check before a decision call.
 
 **MUST statements:**
 
@@ -44,7 +43,6 @@ The owner requires every Python consumer to integrate identically, for errors, A
 - [ ] A loopback unit test passes `haiku` to each rendered module and finds `haiku` as the model selector of its decision call.
 - [ ] A unit test finds the consumer template in the built wheel's package data.
 - [ ] A loopback test raises `KeyboardInterrupt` during a batch and finds the Run cancelled.
-- [ ] A loopback test finds consent asked for a TypeSafe Run and not asked for a `haiku` Run.
 - [ ] Inspection of `sc_agent/templates/consumer.py.j2` finds no prompt text or result handling.
 
 ### Dependencies
```

## REQ-SAG-0103 — docs/sc-agent-types/requirements/REQ-SAG-0103.md

Panel 19 (approved):

```json
{
  "record": "REQ-SAG-0103",
  "before": "A short name MUST NOT encode its provider."
}
```

Panel 19 (approved):

```json
{
  "record": "REQ-SAG-0103",
  "before": "A request MUST NOT require the caller to name a provider."
}
```

Actual before → after diff (base 573fd4cb):

```diff
diff --git a/docs/sc-agent-types/requirements/REQ-SAG-0103.md b/docs/sc-agent-types/requirements/REQ-SAG-0103.md
index be798da8..5f009bc1 100644
--- a/docs/sc-agent-types/requirements/REQ-SAG-0103.md
+++ b/docs/sc-agent-types/requirements/REQ-SAG-0103.md
@@ -23,9 +23,6 @@ Definitions: sc-agent is this project's client library and command-line tool tha
 
 **MUST NOT statements:**
 
-- A short name MUST NOT encode its provider.
-- A request MUST NOT require the caller to name a provider.
-
 ### Rationale
 
 The owner uses OpenRouter, Nous, Together, OpenAI and Anthropic today, and one model can be served by more than one provider. Making the caller pick a provider per call is poor UX and unreliable over time.
@@ -44,4 +41,4 @@ Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.
 - [ ] Unit test: with no provider configured and only the `openrouter` key found, a `haiku` request goes to `openrouter`.
 - [ ] Unit test: requests can be sent through `together` and through `openrouter`.
 - [ ] Unit test: a request that names only a model, with no provider, is sent.
-- [ ] Unit test: the provider that sends to the OpenAI API is named `openai`.
\ No newline at end of file
+- [ ] Unit test: the provider that sends to the OpenAI API is named `openai`.
```

## REQ-SAG-0801 — docs/sc-decision-local/requirements/REQ-SAG-0801.md

Panel 23 (approved):

```json
{
  "record": "REQ-SAG-0801",
  "before": "`sc-agent` MUST NOT hard-code the network address of any local decision runner."
}
```

Panel 23 (approved):

```json
{
  "record": "REQ-SAG-0801",
  "before": "Each local decision runner's network address MUST come from configuration.",
  "after": "Each local decision runner's network address, other than its family's default, MUST come from configuration.",
  "reword_justification": "ANC-035 lets code hold a family's default host and port, and says only addresses other than the default come from configuration. The statement as written asks for more than the owner did. The added words are the owner's limit, and the obligation is otherwise unchanged."
}
```

Actual before → after diff (base 573fd4cb):

```diff
diff --git a/docs/sc-decision-local/requirements/REQ-SAG-0801.md b/docs/sc-decision-local/requirements/REQ-SAG-0801.md
index 9d85e7aa..d12ff307 100644
--- a/docs/sc-decision-local/requirements/REQ-SAG-0801.md
+++ b/docs/sc-decision-local/requirements/REQ-SAG-0801.md
@@ -18,14 +18,12 @@ Definitions: The Jev API is the request and reply format of TypeSafe's Jev decis
 
 **MUST statements:**
 
-- Each local decision runner's network address MUST come from configuration.
+- Each local decision runner's network address, other than its family's default, MUST come from configuration.
 - Each local decision runner MUST be selectable by its name wherever a decision model is selected.
 - Configuration MUST be able to add a local model that runs on another computer.
 
 **MUST NOT statements:**
 
-- `sc-agent` MUST NOT hard-code the network address of any local decision runner.
-
 ### Rationale
 
 People are building local runners that duplicate the Jev API, and they differ only in where they run and how they report their loaded models. decider is an alternative local model to laya with a different connection string.
@@ -50,4 +48,4 @@ Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.
 **Related:**
 
 - ADR-SAG-0001
-- REQ-SAG-0201
\ No newline at end of file
+- REQ-SAG-0201
```

## REQ-SAG-0502 — docs/sc-llm/requirements/REQ-SAG-0502.md

Panel 20 (approved):

```json
{
  "record": "REQ-SAG-0502",
  "before": "sc-agent MUST be able to send a request to any LLM a configured provider serves, not only decision models.",
  "after": "sc-agent MUST be able to send a request to any LLM a configured provider serves."
}
```

Actual before → after diff (base 573fd4cb):

```diff
diff --git a/docs/sc-llm/requirements/REQ-SAG-0502.md b/docs/sc-llm/requirements/REQ-SAG-0502.md
index a1da9a1e..a96f331b 100644
--- a/docs/sc-llm/requirements/REQ-SAG-0502.md
+++ b/docs/sc-llm/requirements/REQ-SAG-0502.md
@@ -18,7 +18,7 @@ Definitions: LLM means large language model. A provider is the service a request
 
 **MUST statements:**
 
-- sc-agent MUST be able to send a request to any LLM a configured provider serves, not only decision models.
+- sc-agent MUST be able to send a request to any LLM a configured provider serves.
 
 ### Rationale
 
@@ -34,4 +34,4 @@ Decision models are a small part of what sc-agent does.
 
 **Related:**
 
-- REQ-SAG-0103
\ No newline at end of file
+- REQ-SAG-0103
```

