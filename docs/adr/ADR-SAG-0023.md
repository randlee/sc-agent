# Decision: SQLite session schema

**Status:** Proposed  
**Version:** 0.1.0  
**Created:** 2026-11-28  
**Last Updated:** 2026-11-28  
**Owner:** randlee  
**Decision Date:** 2026-11-28  

---

## ADR-SAG-0023: SQLite session schema

**Status:** Proposed  

### Related Documents

**Requirements:**

- REQ-SAG-0004
- REQ-SAG-0005
- REQ-SAG-0010

**Architecture Decisions:**

- ADR-SAG-0002
- ADR-SAG-0019
- ADR-SAG-0021

**Design Documents:**

- [Phase M anchors](../plans/phase-m/anchors.json)

**External References:**

- [pi_agent_rust SQLite backend at f788583](https://github.com/Dicklesworthstone/pi_agent_rust/blob/f788583508807ccbfc9d65e6b7f770e4b6c7d50c/src/session_sqlite.rs)
- [SQLite write-ahead logging](https://www.sqlite.org/wal.html)

### Context

Session logging, cache lookup and tool results share a repository database. A successful reply must point to its request without duplicating it, and a tool's schema version must remain independent of the core. Concurrent local processes must be able to write to the same store.

### Decision

- Each repository has one SQLite database for session rows and tool results. sc-agent writes session rows through `sc-agent-sqlite`. This replaces `sessions.jsonl` and separate JSON or JSONL tool-result stores (ANC-023, ANC-031).
- `messages` stores one request per SHA-256. `responses` contains successful model replies that reference those requests. Failed calls go to the general log and create no session row. Each response carries the repository, project, role, tool and session identity (ANC-027, REQ-SAG-0004, REQ-SAG-0005, ADR-SAG-0019).
- The cache matches request SHA-256 and requested model alone (ANC-028).
- Literal core table SQL lives only in `sc-agent-schema`. That crate has no SQLite dependency or upgrade code (ANC-025, ANC-026).
- Each tool declares its own schema version and tables, independently of the core and of other tools. The wheel contains no table definitions. Before schema 1.0, a reader rejects a schema version other than the writer's current version. When a compatibility reader is removed, its tests are removed with it (ANC-002, ANC-003, ANC-032).
- A database lock wait is bounded and cancellable. A lock that remains held after the wait produces a typed lock error. The wait uses no sleep function (L2-43, REQ-SAG-0010).

**Proposed physical schema**

Use `<repository-root>/.sc/sc-agent/sessions.sqlite3` (L2-58), SQLite WAL on a local filesystem and a cancellable lock-wait limit of 5 seconds per operation. Use foreign-key enforcement. The initial core schema version is `0.1.0`. A tool registers a stable owner name, its current schema version and its own table-creation SQL through the SQLite boundary. The core is registered as `sc-agent`. Register a new owner's tables and version atomically. Reject a version mismatch before reading or writing its rows. No pre-1.0 upgrade is proposed.

`messages`

| Column | Type | Null | Key |
| --- | --- | --- | --- |
| request_sha256 | TEXT | No | Primary |
| request_json | TEXT | No | |

`responses`

| Column | Type | Null | Key |
| --- | --- | --- | --- |
| insert_seq | INTEGER | No | Primary |
| session_id | TEXT | No | Unique, ULID |
| request_sha256 | TEXT | No | Foreign to messages |
| parent_session_id | TEXT | Yes | Foreign to responses.session_id |
| kind | TEXT | No | |
| model_requested | TEXT | No | |
| model_answered | TEXT | Yes | |
| provider | TEXT | No | |
| repo | TEXT | No | |
| project | TEXT | No | |
| agent_role | TEXT | No | |
| tool | TEXT | No | |
| tool_version | TEXT | No | |
| attempts | INTEGER | No | |
| usage_json | TEXT | Yes | |
| result_json | TEXT | No | |

`response_questions`

| Column | Type | Null | Key |
| --- | --- | --- | --- |
| session_id | TEXT | No | Primary part 1, foreign to responses.session_id |
| question_id | TEXT | No | Primary part 2 |
| kind | TEXT | No | |
| question_digest | TEXT | No | |

`schema_versions`

| Column | Type | Null | Key |
| --- | --- | --- | --- |
| owner | TEXT | No | Primary |
| schema_version | TEXT | No | |

`run_starts`

| Column | Type | Null | Key |
| --- | --- | --- | --- |
| run_id | TEXT | No | Primary, ULID |
| tool | TEXT | No | |
| tool_version | TEXT | No | |

`run_ends`

| Column | Type | Null | Key |
| --- | --- | --- | --- |
| run_id | TEXT | No | Primary and foreign to run_starts |
| outcome_json | TEXT | No | |

`run_responses`

| Column | Type | Null | Key |
| --- | --- | --- | --- |
| link_seq | INTEGER | No | Primary |
| run_id | TEXT | No | Foreign to run_starts |
| session_id | TEXT | No | Foreign to responses.session_id |
| cached | INTEGER | No | 0 or 1 |

Record one start per run and one end when it closes. A successful send links its new response to the run in the same transaction as the request and response writes. A cache hit adds only a run link. A failed send adds no response link. A run can link the same response more than once. A resumed response can point to its prior session without altering the prior row (ADR-SAG-0019 decision 14, REQ-SAG-0005, ANC-033).

Index `responses(request_sha256, model_requested, insert_seq DESC)`, `response_questions(question_digest)`, and `run_responses(run_id, link_seq)` and `run_responses(session_id)`. The proposed cache returns the matching success with the greatest `insert_seq`. SQLite insert order resolves equal-time responses and avoids relying on process clocks. The sequence is local to the database. The ULID remains the session identifier used by callers.

**Open for the owner**

- WAL or rollback journal. Pick WAL for simultaneous local reads and one writer. Pick rollback journal if a deployment requires shared network storage.

### Rationale

The pi_agent_rust SQLite backend uses pi_session_header(id TEXT, json TEXT), pi_session_entries(seq INTEGER, json TEXT) and pi_session_meta(key TEXT, value TEXT) in each run's file. It uses WAL, a five-second busy timeout and transactions that commit entries with their content-addressed attachments. This proposal takes its transaction boundary, WAL and wait budget, with cancellation during the wait. It replaces opaque entry JSON with separate request and reply keys and independent per-tool versions so one repository can share requests and query its cache across runs.

### Consequences

**Positive:**

- One request can serve several responses and several runs. Tool schemas can change independently of the core.

**Negative:**

- SQLite still permits one writer at a time. A contended write can wait or fail. WAL needs local shared-memory coordination. Before schema 1.0, a reader refuses data written under another schema version.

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
