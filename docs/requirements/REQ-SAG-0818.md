# Requirement: Python API submodule names

**Status:** Draft  
**Version:** 0.1.0  
**Created:** 2026-12-01  
**Last Updated:** 2026-12-01  
**Owner:** Rand Lee  

---

## REQ-SAG-0818: Python API submodule names

**Status:** Draft  

### Requirement Statement

Definitions: A product is one of decidr, agent and sitr.

**MUST statements:**

- A product’s Python API MUST be the submodule of `sc_agent` whose name is the product’s name.

### Rationale

Each product has its own Python submodule in the shared wheel.

### Success Criteria

**Acceptance Criteria:**

- [ ] Inspect the wheel: the Python APIs of decidr, agent and sitr are available as `sc_agent.decidr`, `sc_agent.agent` and `sc_agent.sitr`, respectively.

### Dependencies

**Related:**

- REQ-SAG-0816
- REQ-SAG-0817