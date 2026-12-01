# Requirement: Fork a conversation from an earlier reply

**Status:** Draft  
**Version:** 0.1.0  
**Created:** 2026-12-01  
**Last Updated:** 2026-12-01  
**Owner:** Rand Lee  

---

## REQ-SAG-1003: Fork a conversation from an earlier reply

**Status:** Draft  

### Requirement Statement

Definitions: A reply is a model response identified by its session_id.

**MUST statements:**

- The --fork option MUST accept the session_id of any earlier reply.
- A fork MUST start a conversation with a new conversation_id.

### Rationale

Forking lets a caller branch from an earlier reply.

### Success Criteria

**Acceptance Criteria:**

- [ ] Fork from an earlier reply that is not the last reply and verify that the command accepts its session_id.
- [ ] Fork from an earlier reply and verify that the resulting conversation_id is new.

### Dependencies

**Related:**

- REQ-SAG-1005