# Decision: Session logs load into SQLite

**Status:** Approved  
**Version:** 0.3.0  
**Created:** 2026-11-09  
**Last Updated:** 2026-11-18  
**Owner:** Rand Lee  
**Decision Date:** 2026-11-09  

---

## ADR-SAG-0002: Session logs load into SQLite

**Status:** Approved  

### Related Documents

**Requirements:**

- REQ-SAG-0001
- REQ-SAG-0003
- REQ-SAG-0004
- REQ-SAG-0005

**Architecture Decisions:**

- ADR-SAG-0021

### Context

The owner builds tools that read session logs to tune consumer code, analysing 10,000 to 20,000 or more decisions at a time. One task produced 40,000 sessions, each a single Jev query with its own ULID and question digest.

**Problem Statement:**

Session logs must be separable by repository, type of work and project, kept indefinitely.

### Decision

Session logs load into a local SQLite database.

**Key Principles:**

- Session logs are never rotated or deleted.

### Rationale

SQLite gives indexed retrieval of a response by its question digest.

### Consequences

- Positive: a response is retrieved by its question digest through an indexed SQLite lookup.

### Alternatives Considered
