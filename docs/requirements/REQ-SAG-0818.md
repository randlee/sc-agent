# Requirement: Python API submodule names

**Status:** Draft  
**Version:** 0.2.0  
**Created:** 2026-12-01  
**Last Updated:** 2026-12-25  
**Owner:** Rand Lee  

---

## REQ-SAG-0818: Python API submodule names

**Status:** Draft  

### Requirement Statement


**MUST statements:**

- A product’s Python API MUST be the submodule of `sc_agent` whose name is the product’s name.
- The `sc_agent` module MUST provide every 0.4.1 public name.

### Rationale

Each product has its own Python submodule in the shared wheel. The 0.4.1 public names, on `sc_agent` itself, are `Cancel`, `digest`, `flush`, `log`, `logger`, `send`, `send_batch` and `sitr`. They are the public names of `sc-decidr` 0.4.1, so code written for that release still runs, except for differences its consumers have cleared (ADR-SAG-0019).

Owner ruling (2026-12-25), Rand Lee: "I would not expect public api changes unless they are discussed/cleared w/ consumers."

### Success Criteria

**Acceptance Criteria:**

- [ ] Inspect the wheel: the Python APIs of decidr, agent and sitr are available as `sc_agent.decidr`, `sc_agent.agent` and `sc_agent.sitr`, respectively.
- [ ] A test imports each 0.4.1 public name from `sc_agent` in the installed wheel.

### Dependencies

**Related:**

- REQ-SAG-0816
- REQ-SAG-0817