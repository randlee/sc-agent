# Decision: SQLite session schema

**Status:** Proposed  
**Version:** 0.1.0  
**Created:** 2026-11-28  
**Last Updated:** 2026-11-28  
**Owner:** randlee  
**Decision Date:** 2026-11-28  

---

## ADR-SAG-0022: SQLite session schema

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

- [pi_agent_rust SQLite session backend](https://github.com/Dicklesworthstone/pi_agent_rust/blob/f788583508807ccbfc9d65e6b7f770e4b6c7d50c/src/session_sqlite.rs)

### Context

ADR-SAG-0002 selects SQLite for session logs. The logging sink, cache and tools need one storage contract so a successful model reply can be retrieved without storing its request twice, and each tool can change its tables without changing the core layout.

### Decision

- Each repository has one SQLite database for sc-agent sessions and tool results. sc-agent writes session rows through `sc-agent-sqlite`. Tool result stores use this database. Writes to `sessions.jsonl` and separate JSON or JSONL tool-result stores end (ANC-023, ANC-031).
- Each successful model call adds one response row. Failed calls go to the general log (REQ-SAG-0005).
- A cache hit returns the newest successful response matching the request SHA-256 and requested model. Those two values are the complete cache key (ANC-028, owner decision of 2026-11-24).
- Core table SQL lives as literal text in `sc-agent-schema`. That crate has no SQLite dependency and contains no upgrade code (ANC-025, ANC-026).
- Each tool supplies its own table definitions and declares the schema version it reads and writes. Each tool's schema version is independent of the core schema version and other tools' schema versions. The Python wheel contains no table definitions. Before schema 1.0, a reader rejects a version different from the writer's current version. No older-version reader or upgrade is supported in this period. Removing a compatibility reader also removes its tests (ANC-002, ANC-003, ANC-025, ANC-032).
- When two processes contend for the database, the blocked operation waits within a finite limit and can be cancelled. It reports a lock error if the limit expires and the database stays locked. This wait uses no sleep function (phase M SQLite review, L2-43 and L2-58, REQ-SAG-0010).

**Table list**

| Table | Logical record and key |
| --- | --- |
| `messages` | Request data keyed by request SHA-256 (ANC-027). |
| `responses` | Successful result and query identity, keyed by session ULID and referencing the request SHA-256 (ANC-027, REQ-SAG-0004, REQ-SAG-0005, ADR-SAG-0019). |
| Schema versions | Independent current schema version for the core and each tool (ANC-002, ANC-032). Physical layout is open. |
| Run lifecycle and links | The plan proposes start and end rows keyed by run ULID and a link with run ULID, session ULID and cache-hit state (ADR-SAG-0019 decision 14). Layout and coverage are open. |

**Open for the owner**

- Confirm the repository database path. The plan proposes `<repository-root>/.sc/sc-agent/sessions.sqlite3` (L2-58).
- Confirm physical column names, types and nullability, the initial core schema version and the form of tool registration.
- Confirm the run lifecycle and link table names, link key and whether every run gets both lifecycle records.
- Confirm physical cache and other lookup indexes, plus the tie-breaker if two matching successes are equally recent.
- Confirm the lock-wait limit and journal policy.

### Rationale

The pi_agent_rust SQLite backend separates session metadata from entries and commits references with the data they refer to. Its indexed data and transaction boundaries inform this decision. Its SQLite store is per run and coexists with JSONL, while phase M needs one database per repository and independent tool versions.

### Consequences

**Positive:**

- A cache hit can identify a current session without tying the cached result to the run that produced it, and tools can version their own tables independently.

**Negative:**

- Concurrent tools contend for the same SQLite write lock. A blocked write may wait or fail, and a reader using an unsupported version cannot access that schema before 1.0.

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
