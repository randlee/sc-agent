# Requirement: Base URL overrides for keyed providers

**Status:** Draft  
**Version:** 0.2.0  
**Created:** 2026-12-01  
**Last Updated:** 2026-12-25  
**Owner:** Rand Lee  

---

## REQ-SAG-0815: Base URL overrides for keyed providers

**Status:** Draft  

### Requirement Statement

Definitions: A keyed provider has an API key. A loopback address is a URL whose host is `localhost` or a loopback IP address, so requests to it stay on the same computer. A remote address is any other URL.

**MUST statements:**

- When `Options.base_url` is a remote address for a keyed provider, sc-agent MUST return `config.key_endpoint`.
- When `Options.base_url` is a remote address for a keyed provider, sc-agent MUST send no request.
- When `Options.base_url` is a loopback address for a keyed provider, sc-agent MUST use that address as the provider's endpoint.

### Rationale

A key goes only to its provider's endpoint, or to a server on the same computer. Consumers test their calls against a local server with a keyed model selected, as they did with `sc-decidr` 0.4.1.

Owner decision (2026-12-25), Rand Lee: "Yes.", to the proposal that a key may be sent to an address on the same machine.

### Success Criteria

**Acceptance Criteria:**

- [ ] A test supplies a remote `Options.base_url` for a keyed provider, checks for `config.key_endpoint`, and verifies that no request is sent.
- [ ] A test supplies `Options.base_url` for a keyless provider and checks that the override is allowed.
- [ ] A test supplies a loopback `Options.base_url` for a keyed provider and checks that the request goes to it.
- [ ] A test with no `Options.base_url` checks that a keyed provider's key goes only to the provider row's own `base_url`.

### Dependencies

**Related:**

- REQ-SAG-0103
- REQ-SAG-0401
- REQ-SAG-0812