# Requirement: Created ids are ULIDs

**Status:** Approved  
**Version:** 0.1.1  
**Created:** 2026-11-09  
**Last Updated:** 2026-11-24  
**Owner:** Rand Lee  

---

## REQ-SAG-0001: Created ids are ULIDs

**Status:** Approved  

### Requirement Statement

Definitions: sc-agent is the crates and CLIs of this repository (REQ-SAG-0003). A session log is the session rows in the repository's SQLite database (REQ-SAG-0005). An id is any identifier sc-agent generates, such as a session id or a send id. ULID is the 26-character Crockford base32 Universally Unique Lexicographically Sortable Identifier. UUID means universally unique identifier. API means application programming interface.

**MUST statements:**

- Every id sc-agent generates MUST be a ULID.
- An id whose format an external API defines MUST use that API's format, including UUID where the API defines a UUID.

**MUST NOT statements:**

- sc-agent MUST NOT generate a UUID for an id that no external API defines.
- sc-agent MUST NOT validate the ULID format of an id read from a session log.

### Rationale

One sortable id format across all session logs lets rows from every crate and machine be ordered and joined without conversion.

### Success Criteria

**Acceptance Criteria:**

- [ ] A unit test verifies that every id written to a session log by sc-agent parses as a ULID.
- [ ] A workspace search finds UUID generation only at call sites that build a request for an external API that defines a UUID.

### Product Applicability

**Applies To:**

- All sc-agent crates, the CLI and the PyO3 bindings.