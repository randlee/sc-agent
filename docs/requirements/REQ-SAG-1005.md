# Requirement: Record continuation turn references

**Status:** Draft  
**Version:** 0.1.0  
**Created:** 2026-12-01  
**Last Updated:** 2026-12-01  
**Owner:** Rand Lee  

---

## REQ-SAG-1005: Record continuation turn references

**Status:** Draft  

### Requirement Statement

Definitions: S is the session_id of the reply named in a fork or resume. The conversation_turns table records each turn; previous_session_id is the session_id of the preceding reply.

**MUST statements:**

- A forked turn MUST have a turn number one greater than S's turn number, treating S's turn number as zero if S has no turn row.
- A resumed or forked turn MUST have previous_session_id equal to S.

### Rationale

The turn number and preceding reply preserve a continuation's position and source.

### Success Criteria

**Acceptance Criteria:**

- [ ] Fork from a reply in a conversation and check that the new turn number is one greater than that reply's turn number.
- [ ] Fork from a reply without a turn row and check that the new turn number is 1.
- [ ] Resume or fork from S and check that the resulting turn's previous_session_id equals S.

### Dependencies

**Related:**

- REQ-SAG-1002
- REQ-SAG-1003
- REQ-SAG-1006