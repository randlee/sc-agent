# Requirement: Built-in paid provider key destination

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-01  
**Last Updated:** 2026-12-01  
**Owner:** Rand Lee  

---

## REQ-SAG-0811: Built-in paid provider key destination

**Status:** Approved  

### Requirement Statement

Definitions: A built-in paid service is a provider included with sc-agent that needs an API key. Its built-in endpoint is the base URL in its seed row. A loopback address identifies the machine making a request.

**MUST statements:**

- sc-agent MUST send a built-in paid service’s API key only to that service’s built-in endpoint.

### Rationale

A process listening on a local port could otherwise receive a paid service’s key through a configuration override. This rule applies to loopback addresses as well.

### Success Criteria

**Acceptance Criteria:**

- [ ] A test overrides a built-in paid service’s endpoint with a loopback address and checks that its key is not sent to that address.

### Dependencies

**Related:**

- REQ-SAG-0801