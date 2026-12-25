# Requirement: Configuration adds new providers

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-01  
**Last Updated:** 2026-12-01  
**Owner:** Rand Lee  

---

## REQ-SAG-0813: Configuration adds new providers

**Status:** Approved  

### Requirement Statement

Definitions: A provider row is an entry in the provider table. A credential-variable name is defined by REQ-SAG-0401.

**MUST statements:**

- Loading configuration MUST return an error when it names a provider that already has a row.
- Loading configuration MUST return an error when it gives a provider a credential-variable name that another provider row names.

### Rationale

Configuration adds providers to the provider table.

### Success Criteria

**Acceptance Criteria:**

- [ ] A configuration naming a provider that already has a row fails to load; the error names the provider.
- [ ] A configuration giving a provider a credential-variable name that another provider row names fails to load; the error names the provider and credential-variable name.

### Dependencies

**Requires:**

- REQ-SAG-0401