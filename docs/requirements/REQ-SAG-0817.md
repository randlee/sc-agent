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
- The wheel’s PyPI name MUST be `sc-agent-py`.

### Rationale

One wheel lets users install the Python APIs together.

Owner ruling, Rand Lee (2026-12-25, relayed by ai-lead): the PyPI wheel is named `sc-agent-py`, because another project registered `sc-agent` on PyPI on 2026-12-11.

### Success Criteria

**Acceptance Criteria:**

- [ ] Inspect the wheel and verify it contains the Python APIs of `decidr`, `agent` and `sitr`.
- [ ] Inspect the published wheel metadata and verify its PyPI name is `sc-agent-py`.

### Dependencies

**Related:**

- REQ-SAG-0816
- REQ-SAG-0818