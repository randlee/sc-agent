# Requirement: Rust product package and binary names

**Status:** Draft  
**Version:** 0.1.0  
**Created:** 2026-12-01  
**Last Updated:** 2026-12-01  
**Owner:** Rand Lee  

---

## REQ-SAG-0816: Rust product package and binary names

**Status:** Draft  

### Requirement Statement

Definitions: X is the name of a product.

**MUST statements:**

- Each product X MUST have the Rust package name `sc-X`.
- Each product X MUST have the command-line binary name X.

### Rationale

Consistent names make the command-line and Python interfaces easier to distinguish.

### Success Criteria

**Acceptance Criteria:**

- [ ] Inspect the Rust package manifests and binary targets: `sc-decidr` builds `decidr`, `sc-agent` builds `agent`, and `sc-sitr` builds `sitr`.

### Dependencies

**Related:**

- REQ-SAG-0817