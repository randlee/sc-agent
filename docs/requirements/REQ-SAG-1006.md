# Requirement: Record a resumed turn

**Status:** Draft  
**Version:** 0.1.0  
**Created:** 2026-12-01  
**Last Updated:** 2026-12-01  
**Owner:** Rand Lee  

---

## REQ-SAG-1006: Record a resumed turn

**Status:** Draft  

### Requirement Statement


**MUST statements:**

- A resumed turn's row MUST have S's `conversation_id`.
- A resumed turn's `turn` MUST be S's `turn` plus 1.

### Rationale

Resuming continues the conversation from its last turn.

### Success Criteria

**Acceptance Criteria:**

- [ ] Resume S and check that the new row has the same `conversation_id` as S.
- [ ] Resume S and check that the new row's `turn` is S's `turn` plus 1.

### Dependencies

**Related:**

- REQ-SAG-1002
- REQ-SAG-1003
- REQ-SAG-1005