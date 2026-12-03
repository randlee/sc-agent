# Requirement: Repository-local configuration cannot redirect provider keys

**Status:** Approved  
**Version:** 0.1.0  
**Created:** 2026-12-03  
**Last Updated:** 2026-12-03  
**Owner:** Rand Lee  

---

## REQ-SAG-0135: Repository-local configuration cannot redirect provider keys

**Status:** Approved  

### Requirement Statement

**MUST NOT statements:**

- sc-agent MUST NOT use a provider endpoint that repository-local configuration sets.
- sc-agent MUST NOT use a provider credential-variable name that repository-local configuration sets.

### Rationale

Owner rule: no key leakage allowed. Phase-end review r2 finding #2 found that repository-local configuration, read whenever `.git` exists, can declare a provider with any credential-variable name and any https endpoint; key lookup then reads that variable from the environment, `.env` or the keyring and sends it to the declared host, so a cloned repository could exfiltrate any environment secret. Owner ruling, Rand 2 Dec 2026 (Q26): "global only. Repo-local config may NOT set a provider base_url or key variable; only global config can."

### Success Criteria

**Acceptance Criteria:**

- [ ] Unit test: repository-local configuration that declares a provider with an endpoint does not change the endpoint any request is sent to.
- [ ] Unit test: repository-local configuration that declares a provider with a credential-variable name causes no credential lookup of that variable.