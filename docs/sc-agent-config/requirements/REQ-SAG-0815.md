# Requirement: Base URL overrides for keyed providers

**Status:** Draft  
**Version:** 0.1.0  
**Created:** 2026-12-01  
**Last Updated:** 2026-12-01  
**Owner:** Rand Lee  

---

## REQ-SAG-0815: Base URL overrides for keyed providers

**Status:** Draft  

### Requirement Statement

Definitions: A provider is the service defined by REQ-SAG-0103. A keyed provider names a credential-variable name, as in REQ-SAG-0401; a keyless provider has none. `Options.base_url` is a caller-supplied base URL override.

**MUST statements:**

- When `Options.base_url` is set for a keyed provider, sc-agent MUST return `config.key_endpoint`.
- When `Options.base_url` is set for a keyed provider, sc-agent MUST send no request.

### Rationale

A key goes only to its provider's endpoint.

### Success Criteria

**Acceptance Criteria:**

- [ ] A test supplies `Options.base_url` for a keyed provider, checks for `config.key_endpoint`, and verifies that no request is sent.
- [ ] A test supplies `Options.base_url` for a keyless provider and checks that the override is allowed.
- [ ] A test checks that a keyed provider's key goes only to the provider row's own `base_url`.

### Dependencies

**Related:**

- REQ-SAG-0103
- REQ-SAG-0401
- REQ-SAG-0812