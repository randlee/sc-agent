# Requirement: Loopback sends never use a proxy

**Status:** draft  
**Version:** 0.1.0  
**Created:** 2026-12-02  
**Last Updated:** 2026-12-02  
**Owner:** Rand Lee  

---

## REQ-SAG-0622: Loopback sends never use a proxy

**Status:** draft  

### Requirement Statement

Definitions: A provider send is an HTTP request that `sc-agent` sends to a provider. A loopback base URL is a provider base URL whose host is `localhost`, an IPv4 address in `127.0.0.0/8`, or `::1`. The `proxy` setting is the top-level `proxy` configuration key or its `<TOOL>_PROXY` environment override, as REQ-SAG-0621 defines it.

**MUST NOT statements:**

- A provider send to a loopback base URL MUST NOT go through a proxy, whatever value the `proxy` setting has.

### Rationale

A loopback provider runs on the same host, so a proxy adds nothing and would expose the API key to a third party. Owner ruling, Rand Lee, 2026-12-02, under the standing rule "No key leakage allowed".

### Success Criteria

**Acceptance Criteria:**

- [ ] With `proxy` set to a test proxy URL, a provider send to `http://localhost:<port>`, `http://127.0.0.2:<port>` and `http://[::1]:<port>` reaches the local server and the test proxy logs no request.
- [ ] With `proxy` set to `env` and `HTTP_PROXY` pointing at a test proxy, a provider send to `http://127.0.0.1:<port>` reaches the local server and the test proxy logs no request.

### Dependencies

**Requires:**

- REQ-SAG-0621