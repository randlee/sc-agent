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

Phase A first release surfaces are **crates.io** (the crates listed in `release/publish-artifacts.toml`), **PyPI** (the `sc-decidr` wheel, holding the decidr and sitr APIs; and the standalone `sitr` wheel of ADR-SAG-0005), **Homebrew**, **Scoop**, and **WinGet** (archives containing **decidr** and **sitr**), plus GitHub Release assets from the same tag.

**Key Principles:**

- Customer-facing CLI names on channels are **decidr** and **sitr**.
- The PyPI distribution name is **sc-decidr**. The import name is `sc_agent`.
- No ad-hoc per-channel workflow literals for crate lists or binary names.

### Rationale

- One manifest-driven kit drives all five consumer channels from the same tag.

Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.

Owner ruling, Rand Lee (2026-12-01 layout, relayed by arch-ai 2026-12-02 04:05): one PyPI wheel. The name `sc-agent` in that ruling is replaced by the one below.

Owner ruling, Rand Lee (2026-12-25): "we lost the sc-agent name because we didn't publish earlier, someone else poached the sc-agent wheel name" and "sc-decidr is the decidr wheel used by judge-jev and plan-anchor. why was it removed from publish list?"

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
