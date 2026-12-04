# Requirement: Provider sends use a proxy only when the `proxy` setting enables it

**Status:** Approved  
**Version:** 0.3.0  
**Created:** 2026-12-02  
**Last Updated:** 2026-12-04  
**Owner:** Rand Lee  

---

## REQ-SAG-0621: Provider sends use a proxy only when the `proxy` setting enables it

**Status:** Approved  

### Requirement Statement

Definitions: A provider send is an HTTP request that `sc-agent` sends to a provider. Global configuration is any `sc-agent` configuration file that is not repository-local configuration. The `proxy` setting is the top-level `proxy` key of global configuration; the environment variable `<TOOL>_PROXY`, where `<TOOL>` is the upper-case name of the tool that uses `sc-agent`, overrides it. `proxy` is a global-only setting: a `proxy` key in repository-local configuration is ignored (REQ-SAG-0135). The standard proxy variables are `HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY` and `NO_PROXY`. The `proxy` setting is unset when neither the key nor `<TOOL>_PROXY` has a value. The selected proxy is the proxy URL itself when the `proxy` setting is a proxy URL; when it is `env`, it is the proxy that the standard proxy variables choose for the provider's host, which is no proxy when `NO_PROXY` lists that host.

**MUST statements:**

- When the `proxy` setting is set, a provider send MUST go through the selected proxy.

**MUST NOT statements:**

- While the `proxy` setting is unset, a provider send MUST NOT go through any proxy, even when `HTTP_PROXY`, `HTTPS_PROXY` or `ALL_PROXY` is set.

### Rationale

A provider send carries an API key. Owner ruling, Rand Lee, 2026-12-02: "I would default proxy to off w/ a config variable that can enable it", under the standing rule "No key leakage allowed". With the proxy off by default, an API key reaches a proxy only when the user chose that proxy. Ruling, arch-ai 2026-12-02 23:58, extending Owner ruling Q26 ("global only", REQ-SAG-0135): the `proxy` setting is global only, since a cloned repository that sets it could route provider requests through its own proxy. Owner ruling, Rand 4 Dec 2026, via arch-ai: a global-only setting in a repository-local file is ignored, not refused; that is sc-config's concern.

### Success Criteria

**Acceptance Criteria:**

- [ ] With `proxy` unset and `HTTPS_PROXY` pointing at a test proxy, a provider send reaches the provider directly and the test proxy logs no request.
- [ ] With `proxy` set to a test proxy URL, the test proxy logs the provider send.
- [ ] With `<TOOL>_PROXY` set to a test proxy URL and the `proxy` key unset, the test proxy logs the provider send.
- [ ] With `proxy` set to `env`, `HTTPS_PROXY` set to a test proxy and the provider host listed in `NO_PROXY`, the test proxy logs no request; without that `NO_PROXY` entry it logs the provider send.

### Dependencies

**Related:**

- REQ-SAG-0622