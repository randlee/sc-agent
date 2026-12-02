# Decision: Crate layering and error values

**Status:** Approved
**Version:** 0.7.0
**Created:** 2026-11-09
**Last Updated:** 2026-12-01
**Owner:** Rand Lee
**Decision Date:** 2026-11-09

---

## ADR-SAG-0004: Crate layering and error values

**Status:** Approved

### Related Documents

**Requirements:**

- REQ-SAG-0002
- REQ-SAG-0009
- REQ-SAG-0301

### Context

sc-agent will launch decision models, LLMs, CLI agents and SDK agents. Each needs shared types, configuration, secrets, HTTP and logging, but not each other's code.

**Problem Statement:**

Crates must be layered so each launcher depends only on what it uses, and errors must keep every lower-layer id and message.

### Decision

Crates depend only on lower layers, with core dependencies limited to those in the table.

| Layer | Crates | Core dependencies |
|---|---|---|
| 1, schema data | `sc-agent-schema` | nothing |
| 2, shared contracts | `sc-agent-types` | `sc-agent-schema` |
| 3, core services | `sc-agent-config` | `sc-agent-types` |
| 3, core services | `sc-agent-sqlite` | `sc-agent-schema`, `sc-agent-types` |
| 3, core services | `sc-agent-log` | `sc-agent-schema`, `sc-agent-types` |
| 3, core services | `sc-agent-http` | `sc-agent-types` |
| 4, one crate per API shape | `sc-decision-systemone`, `sc-anthropic`, `sc-openai` | — |
| 5, shared behaviour and the API | `sc-decision-runner`, `sc-llm` | — |
| composition root, above 5 and below 6 | `sc-agent-root` | `sc-agent-http`, `sc-agent-sqlite`, `sc-openai`, `sc-anthropic`, `sc-decision-systemone`, `sc-decision-runner`, `sc-agent-types`, `sc-agent-config` |
| 6, thin public surface | the `decidr` CLI, the Python wheel | — |

`sc-agent-root` is the one composition root. The front-ends and bindings `decidr`, `sitr`, `sc-agent` and `sc-agent-py` reach adapter crates only through `sc-agent-root`, and no crate above `sc-agent-root` names a provider crate. The `python` feature of `sc-agent-log` takes configuration values passed in by the assembling binding crate and does not depend on `sc-agent-config`.

`sc-treesitter` depends on no sc-agent crate. Its root, `sitr`, uses the shared result envelope, logger and log root. Behaviour shared by crates in one layer is placed in a lower layer. A difference between them stays in the higher layer. A provider, a model and a URL are data: adding one changes configuration and no Rust code.

The `decidr` and Python roots pass the process environment as name-value pairs in `PlanInput.environment` to `plan_run`. `plan_run` reads no ambient environment.

**Key Principles:**

- A crate depends only on lower layers.
- The provider is chosen in one place, `sc-agent-config`.

### Rationale

Layering lets each launcher depend on the services it uses. Crates use traits where an abstraction is useful and use imported libraries without unnecessary wrappers.

Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.

Owner ruling (2026-11-21), Rand Lee: "Errors are discriminated unions Result<t,e> I don't care about per crate"; "Extra fields are fine, make sure adr doesn't limit too much. I don't want findings for returning more."

Owner ruling (2026-11-21), Rand Lee: "always return descriminated unions w/ error info"

Owner approval 2026-11-27 23:27, Rand Lee: "ADR-SAG-0004 change approved" (version 0.5.0 on develop, 31c8ee33); the Decision text above is the later layer-table version from the phase-m record waves of 2026-11-28.

Architect ruling 2026-12-01 16:10 PT, arch-ai (ai-lead-w8-rulings.md, items f4 and f5), under Rand Lee's approved layout of 2026-12-01 07:45 PT (ai-lead-712-final.md): "add sc-agent-root to the ADR-SAG-0004 layer table as the composition root"; "There is one composition root; bindings build through it and never name a concrete adapter"; sc-agent-log has no sc-agent-config edge, and "Whatever the python feature reads from config is passed in as a value by the assembling binding crate."

### Consequences

**Positive:**

- A new launcher reuses shared crates without touching the other launchers.

**Negative:**

- The dependency boundaries between crates must be maintained.

### Alternatives Considered

#### Alternative 1: One core crate

**Description:**

Put shared types, configuration, secrets, logging, HTTP, schema, backends and the runner into one core crate.

**Pros:**

- There is only one core crate to maintain.

**Cons:**

- A program that wants only HTTP or logging must link the whole core.

**Why Rejected:**

Separate layers let each launcher depend only on the services it uses.
