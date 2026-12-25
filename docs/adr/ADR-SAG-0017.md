# Decision: First release surfaces via sc-publish

**Status:** Approved  
**Version:** 0.6.0  
**Created:** 2026-11-11  
**Last Updated:** 2026-12-25  
**Owner:** Rand Lee  
**Decision Date:** 2026-11-11  

---

## ADR-SAG-0017: First release surfaces

**Status:** Approved  

### Related Documents

**Requirements:**


**External References:**

- [owner commit a6fca64](https://github.com/randlee/sc-agent/commit/a6fca6409d46900541c46fbb9d1fbfbff968770e) the PyPI rename; version 0.3.0 (2026-11-14, owner-approved) records fourteen published crates including decidr under owner decision `agt-ln6` (OPEN-B-007, ruling 2026-11-14T11:48:19Z).

### Context

Phase A ships libraries, the **decidr** decision CLI, the **sitr** tree-sitter CLI, and one Python wheel. Release must use one manifest-driven kit across five consumer channels.

The problem is that every channel must release from the same tag, and per-channel workflow literals for crate lists or binary names would let the channels list different crates or binaries.

### Decision

Phase A first release surfaces are **crates.io** (the crates listed in `release/publish-artifacts.toml`), **PyPI** (the `sc-agent-py` wheel, holding the decidr and sitr APIs), **Homebrew**, **Scoop**, and **WinGet** (archives containing **decidr** and **sitr**), plus GitHub Release assets from the same tag.

**Key Principles:**

- Customer-facing CLI names on channels are **decidr** and **sitr**.
- The PyPI distribution name is **sc-agent-py**. The name `sc-decidr` is reserved for the decision model.
- No ad-hoc per-channel workflow literals for crate lists or binary names.

### Rationale

- One manifest-driven kit drives all five consumer channels from the same tag.

Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.

Owner ruling, Rand Lee (2026-12-01 layout, relayed by arch-ai 2026-12-02 04:05): one PyPI wheel named `sc-agent`. The 2026-12-25 ruling replaces the name.

Owner ruling, Rand Lee (2026-12-25, relayed by ai-lead): the PyPI wheel is named `sc-agent-py`, because another project registered `sc-agent` on PyPI on 2026-12-11. `sc-decidr` is reserved for the decision model, so it gets no final release that points to the wheel.

### Consequences

**Positive:**

- One tag drives every channel from `release/publish-artifacts.toml`.

**Negative:**

- Workspace `Cargo.toml` must list members literally for kit validation.

### Alternatives Considered

#### Alternative 1: Per-channel workflow literals

**Description:**

Each channel's workflow writes its own crate list and binary names as literals.

**Why Rejected:**

The Key Principles of this record forbid ad-hoc per-channel workflow literals for crate lists or binary names.
