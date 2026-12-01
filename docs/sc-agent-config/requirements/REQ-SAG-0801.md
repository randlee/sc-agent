# Requirement: Local decision runners come from configuration

**Status:** Approved  
**Version:** 0.7.0  
**Created:** 2026-11-09  
**Last Updated:** 2026-11-25  
**Owner:** Rand Lee  

---

## REQ-SAG-0801: Local decision runners come from configuration

**Status:** Approved  

### Requirement Statement

Definitions: The Jev API is the request and reply format of TypeSafe's Jev decision service (ADR-SAG-0001). A local decision runner is a daemon on the user's machine or network that serves a decision model through the Jev API. sc-agent has two, `laya` and `decider`. A runner's network address is its provider row's base URL. A decision model is a model that `sc-agent` can send a decision request to.  A local model is a model-table row whose model is served by a local decision runner.

**MUST statements:**

- Each local decision runner's network address MUST come from its provider row.
- Each local decision runner MUST be selectable by its name wherever a decision model is selected.

**MUST NOT statements:**

### Rationale

People are building local runners that duplicate the Jev API, and they differ only in where they run and how they report their loaded models. decider is an alternative local model to laya with a different connection string.

Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.

### Success Criteria

**Acceptance Criteria:**

- [ ] A unit test configures a local decision runner provider row with a base URL and checks the request goes to that URL with no rebuild.
- [ ] A unit test finds a fixed model id in the model-table row of every local decision runner model.
- [ ] A CLI run of each command that selects a decision model accepts `--model laya` and `--model decider`.
- [ ] A unit test with a stub local runner checks that the request it receives is in the Jev API format.

### Dependencies

**Related:**

- ADR-SAG-0001
- REQ-SAG-0201
