# Requirement: Conversation turn storage

**Status:** Draft  
**Version:** 0.1.0  
**Created:** 2026-12-01  
**Last Updated:** 2026-12-01  
**Owner:** Rand Lee  

---

## REQ-SAG-1001: Conversation turn storage

**Status:** Draft  

### Requirement Statement

Definitions: The core schema is the database schema that holds responses. The conversation turn table is `conversation_turns`, with `session_id TEXT NOT NULL PRIMARY KEY REFERENCES responses(session_id)`, `conversation_id TEXT NOT NULL`, `turn INTEGER NOT NULL CHECK (turn >= 1)`, `previous_session_id TEXT REFERENCES responses(session_id)`, and `UNIQUE (conversation_id, turn)`. A session ID identifies one reply.

**MUST statements:**

- The core schema MUST contain the conversation turn table.
- The core schema MUST support a forward upgrade from version 0.1.0 to version 0.2.0.

### Rationale

The table records the conversation and turn for each reply.

### Success Criteria

**Acceptance Criteria:**

- [ ] Inspect the version 0.2.0 schema: the conversation turn table has the specified columns and constraints.
- [ ] Upgrade a version 0.1.0 core database to version 0.2.0 and inspect the resulting schema.