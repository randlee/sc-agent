# Decision: SQLite session schema

**Status:** Approved  
**Version:** 0.1.0  
**Created:** 2026-11-28  
**Last Updated:** 2026-11-28  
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

Session logging, cache lookup and tool results share a repository database. Session rows are kept indefinitely. A successful reply must point to its request without duplicating it, and a tool's schema version must remain independent of the core. Concurrent local processes must be able to write to the same store.

Rand Lee, 2026-11-28 at 16:13 PST, on journal mode and which answer columns to restore: “1 - WAL, 2 - keep provider, model_answered, usage”.

### Decision

- Each repository has one SQLite database for session rows and tool results. sc-agent writes session rows through the `sc-agent-types::SessionLog` port, implemented by the `sc-agent-sqlite` driven adapter. This replaces `sessions.jsonl` and separate JSON or JSONL tool-result stores (ANC-023, ANC-031).
- `messages` stores one request per SHA-256. `responses` stores one row per successful reply, including the query identity. Failed calls go to the general log and create no session row (ANC-027, REQ-SAG-0004, REQ-SAG-0005).
- Each tool declares its own tables and schema version, independently of the core and other tools. The Python wheel contains no table definitions. Before schema 1.0, a reader rejects any version other than the version it writes. Removing a compatibility reader also removes its tests (ANC-002, ANC-003, ANC-032).
- Literal core table SQL lives only in `sc-agent-schema`. That crate has no SQLite dependency or upgrade code (ANC-025, ANC-026).
- The database uses SQLite WAL on a local filesystem.
- A database lock wait is bounded and cancellable. If the lock remains held at the limit, the operation returns a typed lock error. The wait uses no sleep function (L2-43, REQ-SAG-0010).

**Proposed physical schema**

Use `<repository-root>/.sc/sc-agent/sessions.sqlite3` (L2-58), a cancellable five-second lock-wait limit per operation and foreign-key enforcement. The initial core version is `0.1.0`.

Four tables hold product data. `schema_versions` is a fifth physical table for version metadata only.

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

The run records the tool or app and its mode or subcommand, for example `judge-jev` and `quality`. This replaces separate run start and end tables. The start row survives a run with no answered questions. No current record requires a durable end marker, so the schema does not report whether the run closed (ADR-SAG-0019 decision 14, owner ruling on runs).

`run_entries` (ordered question and answer uses)

| Column | Type | Null | Key |
| --- | --- | --- | --- |
| run_id | TEXT | No | Primary part 1, foreign to runs |
| entry_seq | INTEGER | No | Primary part 2 |
| request_sha256 | TEXT | No | Part 2 of the answer reference |
| session_id | TEXT | No | Part 1 of the answer reference |
| cached | INTEGER | No | 0 or 1 |

The composite foreign key `(session_id, request_sha256)` references the response with that question SHA-256, so an entry cannot pair a question with another question's answer. Within a run, `entry_seq` records question submission order, including batch input order, regardless of when replies finish. Failed calls can leave gaps. The same run may use the same answer at multiple positions (REQ-SAG-0701). A successful send writes its request, response and entry in one transaction. A cache hit adds only an entry for the existing answer. Failed sends create no response or answer entry (REQ-SAG-0005, owner's run ruling).

A tool defines and versions its own result tables in this database. Each result relates to `runs.run_id`, which is the join key. The core defines no tool result tables (ANC-031, ANC-032, owner's run ruling).

`schema_versions` (version metadata)

| Column | Type | Null | Key |
| --- | --- | --- | --- |
| owner | TEXT | No | Primary |
| schema_version | TEXT | No | |

One owner/version row shape serves the core and all tools (ANC-002, ANC-032). The core owner is `sc-agent`. A tool registers its stable owner name, current schema version and table-creation SQL. Register a new owner's tables and version atomically and reject a mismatch before using its tables. This proposal has no pre-1.0 upgrade.

The cache index is `responses_cache_idx` on `responses(request_sha256, model_requested, insert_seq DESC)`. Request SHA-256 and requested model are the complete cache key (ANC-028). The proposal picks the matching success with the greatest `insert_seq`. Insertion order resolves equal-time replies without relying on process clocks. The `run_entries` primary key supports listing a run in entry order.

### Rationale

The pi_agent_rust SQLite backend stores a header, sequenced JSON entries and metadata in a file per run. It uses WAL, a five-second busy timeout and transactions that commit entries with their content-addressed attachments. This proposal uses the same journaling mode and wait budget with cancellation, but stores keyed requests, replies and answer uses in one repository database so tools can share history and cache results across runs.

### Consequences

**Positive:**

- Requests are stored once across replies and runs. Each tool can version its tables independently.

**Negative:**

- The database permits one writer at a time. WAL needs local shared-memory coordination. Incompatible pre-1.0 readers cannot access the affected tables. The database does not record run closure.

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

This isolates run files but spreads a repository's sessions and tool results across files and separates cross-run cache lookup from the storage required by ANC-023, ANC-028 and ANC-031.
