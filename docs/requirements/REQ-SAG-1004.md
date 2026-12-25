# Requirement: Fork from a decision reply

**Status:** Draft  
**Version:** 0.1.0  
**Created:** 2026-12-01  
**Last Updated:** 2026-12-01  
**Owner:** Rand Lee  

---

## REQ-SAG-1004: Fork from a decision reply

**Status:** Draft  

### Requirement Statement

Definitions: A decision reply is a decidr session with no conversation turn row. Its stored request is a `DecisionRequest`. A fork continues a reply in a new conversation. `decision_llm_request` converts a `DecisionRequest` into an LLM request. An assistant message is the message containing the reply in that LLM request.

**MUST statements:**

- When forking from a decision reply, the agent MUST convert its stored request using `decision_llm_request`.
- When forking from a decision reply, the agent MUST append its answer as the assistant message.

### Rationale

A decision reply can be continued in a new conversation.

### Success Criteria

**Acceptance Criteria:**

- [ ] Fork from a decision reply and check that the request is converted with `decision_llm_request`.
- [ ] Fork from a decision reply and check that its answer is appended as the assistant message.