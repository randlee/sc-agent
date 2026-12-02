# sc-agent-config size justification

Consumer: Rand. The crate is at 534 production lines against the 430-line limit, 104 over, measured with `sc-lint lint line-counts` at `fae0c77e`. Delete this note when the crate fits the limit or Rand replaces the limit.

## Ordered review

1. **First check.** The secret lookup adapter is already moved to sc-agent-root (F10, `fae0c77e`); the plain-HTTP key destination check is already in `Target::from_preflight` in sc-agent-types (`e7ae8f0b`). The unused top-level timeout remains held under config F4, and the seeded decider rows remain held under F19. The remaining configuration loader is needed to resolve file, environment and flag inputs and provide source information (ADR-SAG-0020, REQ-SAG-0020).
2. **Duplication.** Model rows deserialize from a keyed object and use sc-config's layered merge; provider rows are combined once with seeds. Flags are resolved in the same flags layer. Runtime planning and doctor code have already moved to sc-agent-root (F12/F13); the secrets adapter moved under F10. The generic `Setting` and the public selection/configuration exports remain under the F16 hold (Rand 2026-12-02, `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md`).
3. **Dependency-provided work.** sc-config provides the file/environment/flag layer merge and provenance used here. Serde deserializes the merged values into typed settings, providers and models. The loader keeps its small validation pass to preserve source-aware errors and mask invalid environment values (REQ-SAG-0020). The file report also lists absent candidate files, which resolved provenance intentionally omits (ADR-SAG-0020).
4. **Dead code.** No uncalled private production function remains in this module. Public configuration and row exports are retained under F16; the catalog is retained under F17; the top-level timeout is retained under F4; the decider seed rows are retained under F19 (Rand 2026-12-02, `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md`). Tests are not included in the production count and remain intact.

## Production features

| Feature | Production lines | What it does and why it stays | Source |
| --- | ---: | --- | --- |
| Imports | 18 | Connects serde, sc-config and shared configuration types used below. | no record |
| Seed and typed provider/model rows | 108 | Defines typed provider/model rows, retry values, seed conversion and keyed model serialization. | REQ-SAG-0019, REQ-SAG-0813 |
| Settings schema and source helpers | 100 | Declares accepted settings, defaults and typed values; reports invalid values with their source. | REQ-SAG-0020; F16 Hold (Rand 2026-12-02, `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md`) |
| Configuration resolution and provenance | 215 | Resolves config files, injected environment and flags; validates settings and builds source and file reports, including absent candidate files. | ADR-SAG-0020, REQ-SAG-0020 |
| Provider and model row APIs | 38 | Merges configured rows with seeds, rejects duplicate providers/key variables and returns sorted model rows. | REQ-SAG-0019, REQ-SAG-0813; F16 Hold (Rand 2026-12-02, `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md`) |
| Repository configuration entry point | 15 | Selects the repository-local `.sc/sc-agent` folder and delegates to the common resolver. | ADR-SAG-0020 |
| Model catalog | 38 | Builds the public provider/model catalog used by the CLI. The `open` field has no separate record; its removal remains held with F17. | REQ-SAG-0501; F17 Hold (Rand 2026-12-02, `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md`) |
| **Total** | **534** | | |

## Removed

This review found no additional production code that can be removed without changing documented behavior or touching a hold. The preceding F10 change moved 168 production lines out of sc-agent-config; sc-agent-root gained 181 lines, for a net increase of 13 across the two crates. F11 was already centralized in sc-agent-types at `e7ae8f0b`.

The remaining 104-line excess stays visible for the next authorized review. No limit was changed.
