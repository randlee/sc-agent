# Requirement: Python product names

**Status:** Draft  
**Version:** 0.2.0  
**Created:** 2026-12-01  
**Last Updated:** 2026-12-25  
**Owner:** Rand Lee  

---

## REQ-SAG-0817: Python product names

**Status:** Draft  

### Requirement Statement

**MUST statements:**

- The Python APIs of `decidr`, `agent` and `sitr` MUST ship in a single wheel.
- The wheel’s PyPI name MUST be `sc-decidr`.

### Rationale

One wheel lets users install the Python APIs together.

Owner ruling (2026-12-25), Rand Lee: "sc-decidr is the decidr wheel used by judge-jev and plan-anchor. why was it removed from publish list?" and "we lost the sc-agent name because we didn't publish earlier, someone else poached the sc-agent wheel name".

### Success Criteria

**Acceptance Criteria:**

- [ ] Inspect the wheel and verify it contains the Python APIs of `decidr`, `agent` and `sitr`.
- [ ] Inspect the published wheel metadata and verify its PyPI name is `sc-decidr`.

### Dependencies

**Related:**

- REQ-SAG-0816
- REQ-SAG-0818