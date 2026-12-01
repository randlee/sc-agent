# Requirement: Model catalog: built-in and configured model rows

**Status:** Approved
**Version:** 0.9.0
**Created:** 2026-11-09
**Last Updated:** 2026-11-26
**Owner:** Rand Lee

---

## REQ-SAG-0102: Model catalog: built-in and configured model rows

**Status:** Approved

### Requirement Statement

Definitions: `sc-agent` is the program this record governs. The model table is the list of model rows sc-agent can use. Each model row has a short name, a model id, a release date and a provider.

**MUST statements:**

- Every model row MUST carry a release date.
- A model request MUST select a row with the newest release date among rows whose short name or model id matches the request.

**MUST NOT statements:**

### Rationale

When a new model is released, short names such as `haiku`, `luna`, `opus` and `sol` must launch it immediately. Hard-coded rows go stale quickly, so configuration can add rows.

Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.

### Success Criteria

**Acceptance Criteria:**

- [ ] A unit test verifies that model rows are sorted by release date, newest first.
- [ ] A unit test verifies that a request by short name or model id selects a matching row with the newest release date.
- [ ] A unit test verifies that a model row with no release date fails to load.

### Dependencies

**Related:**

- REQ-SAG-0103
