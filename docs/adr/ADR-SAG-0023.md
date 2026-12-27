# Decision: SQLite session schema

**Status:** Approved  
**Version:** 0.3.0  
**Created:** 2026-11-28  
**Last Updated:** 2026-12-27  
**Owner:** randlee  
**Decision Date:** 2026-11-28  

---

## ADR-SAG-0023: SQLite session schema

**Status:** Approved  

### Related Documents

**Requirements:**

- REQ-SAG-0004
- REQ-SAG-0005
- REQ-SAG-0010

**Architecture Decisions:**

- ADR-SAG-0019
- ADR-SAG-0021

**Design Documents:**

- [Phase M anchors](../plans/phase-m/anchors.json)

**External References:**

- [pi_agent_rust SQLite backend at f788583](https://github.com/Dicklesworthstone/pi_agent_rust/blob/f788583508807ccbfc9d65e6b7f770e4b6c7d50c/src/session_sqlite.rs)
- [SQLite write-ahead logging](https://www.sqlite.org/wal.html)

### Context

Session logging, cache lookup and tool results share one database per computer. Session rows are kept indefinitely. A successful reply must point to its request without duplicating it, and a tool's schema version must remain independent of the core. Concurrent local processes must be able to write to the same store.

Rand Lee, 2026-11-28 at 16:13 PST, on journal mode and which answer columns to restore: “1 - WAL, 2 - keep provider, model_answered, usage”.

Rand Lee, 2026-12-02, on the cache key: “System prompt should be in the cache key. the sha256 must contain all info sent to the model for decision. if system prompt changes, you could get a different answer, which would be a badly designed cache.”

Rand Lee, 2026-12-25, on where the database lives: “I thought there was one db per computer.  Do we have one db per repo now?  Where is it located?” and, on the file inside each checkout, “Then the db get lost easily”. On its purpose: “Today, most teams delete the files, they are so big. I have no cross phase or cross repo analysis available”.

Rand Lee, 2026-12-25, on what the reply cache tells apart: “Actually, #4 would would distinguish 'providers' not servers?”

Rand Lee, 2026-12-26, on result tables: “The run results should should be saved to SQLite for both tools. This centralizes them with common schema for reporting improvements and remove clutter from repos”. Approved 2026-12-27.

### Decision

- Each computer has one SQLite database for session rows and tool results, shared by every repository and worktree on it. sc-agent writes session rows through the `sc-agent-types::SessionLog` port, implemented by the `sc-agent-sqlite` driven adapter. This replaces `sessions.jsonl` and separate JSON or JSONL tool-result stores (ANC-023, ANC-031).
- `messages` stores one request per SHA-256. `responses` stores one row per successful reply, including the query identity. Failed calls go to the general log and create no session row (ANC-027, REQ-SAG-0004, REQ-SAG-0005).
- Each tool declares its own tables and schema version, independently of the core and other tools. Judging results are the exception: every tool writes them to one common set of result tables, which has its own owner name and schema version. The Python wheel contains no table definitions. Before schema 1.0, a reader rejects any version other than the version it writes. Removing a compatibility reader also removes its tests (ANC-002, ANC-003, ANC-032).
- Shipped core and common result table SQL lives only in `sc-agent-schema`. Callers may supply read-only SQL as data through `SessionLogReader`, pinned to the core schema version. The schema crate has no SQLite dependency or upgrade code (ANC-025, ANC-026).
- The database uses SQLite WAL on a local filesystem.
- A database lock wait is bounded and cancellable. If the lock remains held at the limit, the operation returns a typed lock error. The wait uses no sleep function (L2-43, REQ-SAG-0010).

**Proposed physical schema**

Use `sessions.sqlite3` in the global folder of ADR-SAG-0020: `SC_AGENT_HOME` when it is nonempty, else `~/.sc-agent`. An explicit configuration directory chooses configuration files only (ADR-SAG-0020, REQ-SAG-0019); neither it nor a log folder moves the database. The `root` argument of the wheel's `database` and `reader` names another folder that holds a `sessions.sqlite3`; without it they use the global folder. Databases written to the earlier path, `<repository-root>/.sc/sc-agent/sessions.sqlite3`, are left as they are and are not read. The database has a cancellable five-second lock-wait limit per operation and foreign-key enforcement. The initial core version is `0.1.0`.

Five tables hold product data. `schema_versions` is a sixth physical table for version metadata only.

`messages` (decision-question)

| Column | Type | Null | Key |
| --- | --- | --- | --- |
| request_sha256 | TEXT | No | Primary |
| request_json | TEXT | No | |

`responses` (decision-answer)

| Column | Type | Null | Key |
| --- | --- | --- | --- |
| insert_seq | INTEGER | No | Primary |
| session_id | TEXT | No | Unique, ULID and part 1 of the answer-reference key |
| request_sha256 | TEXT | No | Foreign to messages and part 2 of the answer-reference key |
| model_requested | TEXT | No | |
| model_answered | TEXT | Yes, when the reply reports none | |
| provider | TEXT | No | |
| repo | TEXT | No | |
| project | TEXT | No | |
| agent_role | TEXT | No | |
| tool | TEXT | No | |
| tool_version | TEXT | No | |
| usage_json | TEXT | Yes, when the reply reports none | |
| result_json | TEXT | No | |

The answer foreign key already represents one message to many replies. Both tables also store LLM history. The stored message and reply provide the context for continuing a decision session as an LLM session (ANC-027, ANC-033).

The unique answer-reference key is `(session_id, request_sha256)`. The answer keeps the original successful query identity, including the producing tool and its released version (REQ-SAG-0004). A cached answer keeps that identity when another tool uses it. The run's tool is the current user of the answer. A run ID is not stored on the answer.

**Removed answer columns.** The answer table omits `attempts`, `kind` and `parent_session_id` as separate columns.

`runs` (one row at run start)

| Column | Type | Null | Key |
| --- | --- | --- | --- |
| run_id | TEXT | No | Primary, ULID |
| tool | TEXT | No | |
| mode | TEXT | No | |

The run records the tool or app and its mode or subcommand, for example `judge-jev` and `quality`. The start row survives a run with no answered questions (ADR-SAG-0019 decision 14).

`run_ends` (successful run completion)

| Column | Type | Null | Key |
| --- | --- | --- | --- |
| run_id | TEXT | No | Primary, foreign to runs |

After the last entry commits and all submitted work completes successfully, `SessionLog::record_run_end` inserts the run end, including for a successfully closed empty run. A run without an end record is incomplete; errors remain in the general log. The five product tables are append-only; recording an end never updates the start row.

`run_entries` (ordered question and answer uses)

| Column | Type | Null | Key |
| --- | --- | --- | --- |
| run_id | TEXT | No | Primary part 1, foreign to runs |
| entry_seq | INTEGER | No | Primary part 2 |
| request_sha256 | TEXT | No | Part 2 of the answer reference |
| session_id | TEXT | No | Part 1 of the answer reference |
| cached | INTEGER | No | 0 or 1 |

The composite foreign key `(session_id, request_sha256)` references the response with that question SHA-256, so an entry cannot pair a question with another question's answer. Within a run, `entry_seq` starts at 0 and records question submission order, including batch input order, regardless of when replies finish. Failed calls can leave gaps. The same run may use the same answer at multiple positions (REQ-SAG-0701). A successful send writes its request, response and entry in one transaction. A cache hit adds only an entry for the existing answer. Failed sends create no response or answer entry (REQ-SAG-0005, owner's run ruling).

A tool defines and versions its own tables in this database, other than the common result tables. Every app or tool record carries `run_id`, referencing `runs.run_id`, and `session_id` when it refers to one reply. The tool's Python package owns the definitions and forward-upgrade statements of those tables; `sc-agent-schema` owns the definitions of the common result tables, which have no upgrade steps before schema 1.0; the wheel provides the generic Database open, register_schema, execute and query surface, with no per-tool Rust crate. The core session schema defines no result tables (ANC-031, ANC-032).

`schema_versions` (version metadata)

| Column | Type | Null | Key |
| --- | --- | --- | --- |
| owner | TEXT | No | Primary |
| schema_version | TEXT | No | |

One owner/version row shape serves the core and all tools (ANC-002, ANC-032). The core owner is `sc-agent`. A tool registers its stable owner name, current schema version and table-creation SQL. A new store registers the owner directly at its current version; no upgrade steps run. For a tool owner, registration may supply an ordered chain of forward steps (from_version, to_version, statements). Verify a complete path from the stored version to the requested current version before changing anything; otherwise return the existing typed version-mismatch error. The adapter commits each step and its schema_versions update atomically under the same cancellation, lock-wait and error rules. Before 1.0 there is no automatic drop/recreate fallback and no older-version reader. Reads use only the resulting current version. Core registration has no upgrade steps before 1.0 and rejects a mismatch; schema contains no upgrade code (ANC-002, ANC-003, ANC-025).

The cache index is `responses_cache_idx` on `responses(request_sha256, model_requested, insert_seq DESC)`. The complete cache key is `request_sha256`, the SHA-256 of the prepared request exactly as sent to the provider (model id, system prompt, messages and all wire parameters), plus the requested model (ANC-028, owner's cache-key ruling) and the provider the request goes to (owner's ruling of 2026-12-25). The same model can be served by more than one provider, and a reply from one provider is never returned for a request to another. The lookup compares the `provider` column of `responses`. Any change to what is sent is a cache miss. Rows written before this rule simply miss; there is no migration. The proposal picks the matching success with the greatest `insert_seq`. Insertion order resolves equal-time replies without relying on process clocks. The `run_entries` primary key supports listing a run in entry order. Add `run_entries_session_idx` on `run_entries(session_id, request_sha256)` for reverse lookup of entries for a response. Further indexes are added when a named query needs one; no other new filter index is part of this design.

`SessionLogReader` is a separate read-only port beside `SessionLog`; cache lookup stays on the writer. Both ports are open traits that other crates may implement. The SQLite adapter opens a separate read-only handle. Its SQLite authorizer allows SELECT, reads, functions and recursive queries, and allows transaction commands only when the reader starts or ends its own read transaction; it denies all other actions, including writes, attachment and write-capable connection commands. The reader returns all rows from the read-only query without imposing a row limit. The wheel exposes a separate reader object and decodes session-by-id and run-by-id results into typed values. A reader checks the expected core and joined tool schema versions before querying; it never upgrades a store. ULID creation time supplies time filtering; no timestamp column is added.

### Rationale

The pi_agent_rust SQLite backend stores a header, sequenced JSON entries and metadata in a file per run. It uses WAL, a five-second busy timeout and transactions that commit entries with their content-addressed attachments. This proposal uses the same journaling mode and wait budget with cancellation, but stores keyed requests, replies and answer uses in one database per computer so tools can share history and cache results across runs and repositories.

### Consequences

**Positive:**

- Requests are stored once across replies and runs. Each tool can version its tables independently.

**Negative:**

- The database permits one writer at a time. WAL needs local shared-memory coordination. Incompatible pre-1.0 readers cannot access the affected tables.

### Alternatives Considered

#### Alternative 1: Retain separate JSONL stores

**Description:**

Append requests and replies to JSONL and let each tool keep a separate result file.

**Why Rejected:**

This permits independent append logs but leaves duplicate request data and preserves file-based stores that ANC-023, ANC-027 and ANC-031 replace.

#### Alternative 2: Use a SQLite database per run

**Description:**

Follow the per-run SQLite store in pi_agent_rust, with a separate catalog for cross-run discovery.

**Why Rejected:**

This isolates run files but spreads sessions and tool results across files and separates cross-run cache lookup from the storage required by ANC-023, ANC-028 and ANC-031.
