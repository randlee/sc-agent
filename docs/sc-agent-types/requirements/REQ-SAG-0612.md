# Requirement: Decision model listing request

**Status:** Draft  
**Version:** 0.1.0  
**Created:** 2026-12-01  
**Last Updated:** 2026-12-01  
**Owner:** Rand Lee  

---

## REQ-SAG-0612: Decision model listing request

**Status:** Draft  

### Requirement Statement

Definitions: `Decision` is the provider API trait in `sc-agent-types`. `Request` is the request type returned by the trait. `models_request` is the model listing request previously provided as a free function in each shape crate.

**MUST statements:**

- `Decision::models` MUST return a `Request` for model listing.

### Rationale

Putting the model listing request through the provider gives callers one provider API.

### Success Criteria

**Acceptance Criteria:**

- [ ] A `Decision` implementation exposes `models()` returning a `Request` for model listing.