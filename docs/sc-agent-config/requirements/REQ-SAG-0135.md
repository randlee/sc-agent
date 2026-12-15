# Requirement: Repository-local configuration cannot set a global-only setting

**Status:** Approved  
**Version:** 0.3.0  
**Created:** 2026-12-03  
**Last Updated:** 2026-12-04  
**Owner:** Rand Lee  

---

## REQ-SAG-0135: Repository-local configuration cannot set a global-only setting

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- When repository-local configuration is the only configuration that defines a provider, sc-agent MUST omit that provider from the provider table.

**MUST NOT statements:**

- sc-agent MUST NOT use a global-only setting that repository-local configuration sets.
- A global-only setting in repository-local configuration MUST NOT cause a load error.

### Rationale

Owner rule: no key leakage allowed. Phase-end review r2 finding #2 found that repository-local configuration, read whenever `.git` exists, can declare a provider with any credential-variable name and any https endpoint; key lookup then reads that variable from the environment, `.env` or the keyring and sends it to the declared host, so a cloned repository could exfiltrate any environment secret. Owner ruling, Rand 2 Dec 2026 (Q26): "global only. Repo-local config may NOT set a provider base_url or key variable; only global config can." Ruling, arch-ai 2026-12-02 23:58, extended this to `proxy` (REQ-SAG-0621). Owner ruling, Rand 4 Dec 2026, via arch-ai: secrets never come from configuration files, and a global-only setting in a repository-local file is ignored rather than refused. Ignoring it is sc-config's concern; sc-agent adds no refusal of its own. sc-config 0.4.0 `StandardLayers` has no global-only filter, so until sc-config provides one this outcome is unmet. A provider defined only in repository-local configuration has its `base_url` ignored and so lacks a required field; omitting it keeps the load error-free.

### Success Criteria

**Acceptance Criteria:**

- [ ] Unit test: repository-local configuration that sets `providers.<name>.base_url` for a provider also defined in the user folder loads without error and does not change the endpoint any request is sent to.
- [ ] Unit test: repository-local configuration that sets `providers.<name>.key` for a provider also defined in the user folder loads without error and causes no credential lookup of that variable.
- [ ] Unit test: repository-local configuration that sets `proxy` loads without error and leaves the `proxy` setting at its user-folder value.
- [ ] Unit test: a provider defined only in repository-local configuration, with a `base_url`, loads without error and has no row in the provider table.

### Dependencies

**Related:**

- REQ-SAG-0019
- REQ-SAG-0621
- ADR-SAG-0020
