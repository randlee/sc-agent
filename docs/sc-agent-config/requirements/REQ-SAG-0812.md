# Requirement: Provider key destination

**Status:** Approved  
**Version:** 1.1.0  
**Created:** 2026-12-01  
**Last Updated:** 2026-12-25  
**Owner:** Rand Lee  

---

## REQ-SAG-0812: Provider key destination

**Status:** Approved  

### Requirement Statement

Definitions: A provider is the service defined by REQ-SAG-0103. A key is the secret defined by REQ-SAG-0013. A provider’s endpoint is the URL its provider row gives, or the loopback address (REQ-SAG-0815) that `Options.base_url` gives in its place.

**MUST statements:**

- sc-agent MUST send a provider’s key only to that provider’s endpoint.

### Rationale

A provider row identifies the endpoint for the provider the key is configured for. REQ-SAG-0013 also applies to requests carrying keys.

Owner decision (2026-12-25), Rand Lee: "Yes.", to the proposal that a key may be sent to an address on the same machine.

### Success Criteria

**Acceptance Criteria:**

- [ ] A test sends requests for providers with different endpoints and verifies each key is sent only to its own provider’s endpoint.

### Dependencies

**Related:**

- REQ-SAG-0013
- REQ-SAG-0103