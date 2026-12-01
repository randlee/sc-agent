# Requirement: Resume the last conversation turn

**Status:** Draft  
**Version:** 0.1.0  
**Created:** 2026-12-01  
**Last Updated:** 2026-12-01  
**Owner:** Rand Lee  

---

## REQ-SAG-1002: Resume the last conversation turn

**Status:** Draft  

### Requirement Statement

Definitions: `agent.not_last_turn` is the error for a resume from a reply that is not the last turn.

**MUST statements:**

- `agent send --resume --session-id S` MUST accept `S` only when `S` is the last turn of its conversation.
- When `S` is not the last turn of its conversation, `agent send --resume --session-id S` MUST return `agent.not_last_turn` without sending a request.

### Rationale

Branching from an earlier reply uses `--fork`.

### Success Criteria

**Acceptance Criteria:**

- [ ] Resume an earlier reply and check that the error is `agent.not_last_turn` and no request is sent.
- [ ] Resume the last turn and check that it is accepted.

### Dependencies

**Related:**

- REQ-SAG-1005
- REQ-SAG-1006