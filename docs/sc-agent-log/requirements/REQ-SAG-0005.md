# Requirement: Session log rows and run links

**Status:** Approved  
**Version:** 0.8.2  
**Created:** 2026-11-09  
**Last Updated:** 2026-11-25  
**Owner:** Rand Lee  

---

## REQ-SAG-0005: Session log rows and run links

**Status:** Approved  

### Requirement Statement

Definitions: A query is one decision request sent through `send`, or one request of a `send_batch` call. A query's session log is the session rows in the repository's SQLite database. A session row is the record of one query whose model call succeeded and its result. A failed call is one that ends in an error (auth, busy, quota, network or cancel).

**MUST statements:**

- For every query whose model call succeeded, sc-agent MUST append a session row to the query's session log.
- The error of a failed call MUST go to the general log.

**MUST NOT statements:**

- sc-agent MUST NOT append a session row for a failed call.

### Rationale

Every successfully answered query from every tool lands in the session log, while errors go to the general log.

### Success Criteria

**Acceptance Criteria:**

- [ ] Three sends with `repo` `github.com/randlee/sc-agent`, `agent_role` `rust-developer` and `project` `phase-b` add three rows.
- [ ] One Python `sc_agent.send` adds one row.
- [ ] A `decidr` CLI send with `repo` `github.com/randlee/sc-agent`, `agent_role` `rust-developer` and `project` `phase-b` adds one row.
- [ ] A query sent four times after three busy responses adds one row.
- [ ] A send that fails with a 401 adds no row.

### Dependencies

**Related:**

- REQ-SAG-0003
- REQ-SAG-0004
- REQ-SAG-0102
- REQ-SAG-0601
- ADR-SAG-0019
- ADR-SAG-0021
