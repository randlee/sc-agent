# Requirement: Default resend statuses

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-01  
**Last Updated:** 2026-12-01  
**Owner:** Rand Lee  

---

## REQ-SAG-0611: Default resend statuses

**Status:** Approved  

### Requirement Statement

Definitions: sc-agent sends requests to model providers. HTTP is Hypertext Transfer Protocol. An HTTP status code is the number in an HTTP response. The default status table is the list of HTTP status codes sc-agent supplies as eligible for resending when neither the provider nor the model supplies different response rules. Resending means transmitting the same request again after a failed send.

**MUST statements:**

- The default status table MUST list every HTTP status code in the inclusive range 503–504 as eligible for resending.

**MUST NOT statements:**

- The default status table MUST NOT list HTTP status code 500 as eligible for resending.

### Rationale

The owner chose to retry busy or similar responses expected to succeed on another attempt (Rand Lee, 2026-11-30).

### Success Criteria

**Acceptance Criteria:**

- [ ] A unit test checks that the default status table lists 503 and 504 as eligible for resending.
- [ ] A unit test checks that the default status table does not list 500 as eligible for resending.

### Dependencies

**Related:**

- REQ-SAG-0601