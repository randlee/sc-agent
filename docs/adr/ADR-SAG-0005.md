# Decision: One combining sc-agent wheel and a standalone sitr wheel; binding code behind a python feature

**Status:** Approved  
**Version:** 0.5.0  
**Created:** 2026-11-09  
**Last Updated:** 2026-12-01  
**Owner:** Rand Lee  
**Decision Date:** 2026-11-09  

---

## ADR-SAG-0005: One combining sc-agent wheel and a standalone sitr wheel; binding code behind a python feature

**Status:** Approved  

### Related Documents

**Requirements:**

- REQ-SAG-0301
- REQ-SAG-0303

**Architecture Decisions:**

- ADR-SAG-0004
- ADR-SAG-0019
- ADR-SAG-0021

### Context

`sc-treesitter` is the tree-sitter library with two query surfaces: the Python API and the `sitr` CLI. decidr, sc-agent and sitr each have a Python binding.

**Problem Statement:**

The Python bindings and the CLIs need PyO3 and clap, but a Rust caller of a library needs neither. A Python process that uses decidr and sitr together needs one sc-observability logger and one config load, while sitr must also install on its own. Registry names limit the choice: on PyPI `decidr` and `agent` are taken, `sc-agent` is free, and `sitr` and `sc-decidr` are ours. Without one rule for where binding code lives, the same PyO3 code would be written once per wheel.

### Decision

Rand's crate, wheel and release layout, approved 1 Dec 2026 07:45 PT (arch-ai ruling, wave 8 items f3 and f6):

- `sc-agent-py` builds the one PyPI `sc-agent` wheel. It registers the bindings of `decidr`, `sc-agent` and `sitr` as `sc_agent.decidr`, `sc_agent.agent` and `sc_agent.sitr`, with one sc-observability logger and one sc-config load shared. `sc-agent-py` is not published to crates.io.
- The crate `sitr` depends on `sc-treesitter` and builds the standalone PyPI `sitr` wheel, imported as `import sitr`. Its README says "sitr is also packaged as part of sc-agent with shared infrastructure".
- The `decidr`, `sc-agent` and `sitr` crates carry their PyO3 binding code only behind a `python` feature that is off by default. `sc-agent-py` only assembles those bindings; no binding code is written twice.
- The shared PyO3 logger seam (`PyLogger`, `logger_for`, `respond`, `respond_error`) lives in `sc-agent-log` behind its `python` feature, off by default. The seam only converts a Python logger argument into an `Arc<Logger>` and maps errors to Python; logging logic stays in the core of `sc-agent-log`.
- The `sitr` binary is its own crate, `sitr`, over `sc-treesitter`; there is no `sc-treesitter-py` crate (ADR-SAG-0021). `sc-treesitter` has no PyO3 and no clap.

**Key Principles:**

- A build without the `python` feature has no PyO3 in its dependency tree.
- Each product's PyO3 code lives in that product's crate; `sc-agent-py` only assembles.
- `sc-treesitter` pulls in no PyO3 or clap.

### Rationale

Keeping PyO3 behind an off-by-default `python` feature and clap in the CLI crates keeps each library's dependency set small. One combining wheel gives a Python process one copy of sc-observability, one Logger and one config load for decidr, agent and sitr calls (ADR-SAG-0021). A standalone `sitr` wheel lets sitr users install it without decidr. PyPI `sc-agent` is used because `decidr` and `agent` are taken. Putting the logger seam in `sc-agent-log` gives every binding the same logger conversion without writing it twice.

Source: Rand, 1 Dec 2026 07:39 PT, "I thought sc-agent wheel combined/integrated all crates w/ shared sc-observability logger, sc-config"; approved 07:45 PT. Logger seam: arch-ai ruling 01M8S4NGRW1XPZQ0AV5M8SB6ZS (Option A). This amends version 0.4.0 (2026-11-22), which built the sitr API into the sc-decidr wheel.

Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.

### Consequences

**Positive:**

- A Rust caller of `sc-treesitter`, `sc-agent-log` or a product crate compiles no PyO3 unless it enables `python`.
- One logger instance is shared across `sc_agent.decidr` and `sc_agent.sitr` in the combined wheel.
- sitr can be installed alone from PyPI.

**Negative:**

- Installing the `sc-agent` wheel always installs the decidr, agent and sitr APIs.
- sitr is shipped in two wheels, so a release publishes both.
- Each product crate carries a `python` feature and its gating in its manifest.

### Alternatives Considered

#### Alternative 1: PyO3 bindings and CLI inside sc-treesitter with no feature gates

**Description:**

Build the extension module and `sitr` from `sc-treesitter` with all dependencies always on.

**Pros:**

- One crate.

**Cons:**

- Every caller compiles PyO3, clap and sc-observability.

**Why Rejected:**

The library must carry no PyO3 or clap.

#### Alternative 2: Binding code written in sc-agent-py

**Description:**

Write all PyO3 code in `sc-agent-py` and keep the product crates free of Python.

**Pros:**

- No `python` feature in the product crates.

**Cons:**

- The standalone `sitr` wheel would need its own copy of the sitr binding.

**Why Rejected:**

The approved layout forbids writing binding code twice; `sc-agent-py` only assembles.

#### Alternative 3: Only the combined wheel, no standalone sitr wheel

**Description:**

Ship sitr only inside the `sc-agent` wheel.

**Pros:**

- One wheel to release.

**Cons:**

- A sitr user must install decidr and agent too.

**Why Rejected:**

Rand asked to publish sitr alone on PyPI and keep it inside sc-agent (1 Dec 2026 07:26 PT).

#### Alternative 4: sitr inside sc-treesitter behind a cli feature

**Description:**

Build the `sitr` binary from `sc-treesitter` behind a non-default `cli` feature.

**Pros:**

- One crate fewer.

**Cons:**

- Feature gates and `required-features` in the library manifest.

**Why Rejected:**

The reduction plan's layout lists `sc-treesitter` and `sitr` as two parts of one row, and the rewrite builds them as two crates; a feature gate would add manifest rules for no gain.
