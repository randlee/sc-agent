# sc-agent-sqlite size review

Consumer: Rand, reviewing the 640-line crate limit. Delete this note once the crate fits or the owner replaces that limit. The review began at 704 production lines and now has **686**, 46 over the unchanged limit. Counts use sc-lint's production-line classifier and exclude test code.

The ordered review found these candidates:

1. **First check:** `Db::query_rows_inner` accepted a deadline and read-only flag that its only two callers always supplied as `ctx.deadline` and `true`; removed that layer and made both use `query_rows`. The one-call `read_rows` wrapper was inlined into the reader's existing read transaction, and the one-call `optional_json` wrapper into response encoding. The existing read-only, cancellation, version-snapshot and nullable-column tests are unchanged.
2. **Duplication:** `with_context` and its operation limit are F7 held; the per-step upgrade path and version re-read are F8 held. The reader and writer transaction code looks similar, but the reader uses a read transaction with an authorizer and rolls it back, while the writer requires an immediate transaction and commits or reports rollback failure; merging them would change the behavior required by ADR-SAG-0023. The reader's `open_reader` is used by the deterministic snapshot test, which replaces the authorizer to interpose the version change; it stays to preserve that test.
3. **Dependency-provided:** both query paths already use rusqlite through the shared `rows` function and `serde_json` for the wire values. Reader parameter conversion uses `bind`, while the writer uses `params` to add parameter-index detail; swapping to `params` would change reader error messages (F10 was optional). The busy-handler/executor replacement by an external crate is F9 held. Sources: ADR-SAG-0023; Rand 2026-12-02, `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md`.
4. **Dead code:** the unused public-wrapper review in `agt-f7qv` found no additional proven SQLite deletion. `cargo-shear` found an unrelated decidr dependency and no SQLite dependency candidate. Schema registration and upgrade code remain because they have production callers and tests, not merely test-only references.

| Feature | Production lines | What it does and why it stays | Source |
| --- | ---: | --- | --- |
| Imports and store contracts | 48 | Defines the store statements, cancellable context, schema descriptions and database handle. | ADR-SAG-0023; REQ-SAG-0010 |
| Cancellation and lock handling | 57 | Bounds SQLite busy waiting and maps cancellation and lock failures. | ADR-SAG-0023; REQ-SAG-0010 |
| SQLite value conversion | 48 | Binds supported scalar values and refuses unsupported results without fabricating values. | REQ-SAG-0002; ADR-SAG-0023 |
| Version mismatch helper | 11 | Reports the owner and expected/stored schema version. | ADR-SAG-0023 |
| Upgrade path, F8 held | 19 | Checks that the requested version has a complete ordered path before writes. | ADR-SAG-0023; Rand 2026-12-02, `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md` |
| Stored-version read | 34 | Reads and validates the owner version for writers and readers. | ADR-SAG-0023 |
| SQL execution and rows | 48 | Executes statements and converts query results; both read paths share the row executor. | ADR-SAG-0023; REQ-SAG-0002 |
| Database open and queries | 49 | Opens WAL/foreign-key stores and provides read-only and atomic execution APIs. | ADR-SAG-0023 |
| Schema registration | 40 | Creates the version catalog and registers a new owner's tables and version. | ADR-SAG-0023 |
| Upgrade execution, F8 held | 39 | Applies each complete-path upgrade with an atomic version update. | ADR-SAG-0023; Rand 2026-12-02, `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md` |
| Atomic transactions | 36 | Commits successful writes and retains the original error when rollback fails. | ADR-SAG-0023; REQ-SAG-0002 |
| Log adapter imports | 23 | Imports the shared contracts and SQLite components needed by the adapter. | ADR-SAG-0023 |
| Operation context, F7 held | 8 | Sets the bounded operation deadline and invokes the operation. | ADR-SAG-0023; Rand 2026-12-02, `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md` |
| Log statement encoding | 44 | Encodes messages, responses and run entries for the store. | ADR-SAG-0023 |
| Log writes and cache reads | 73 | Writes successful exchanges and returns the newest matching cached response. | ADR-SAG-0023; REQ-SAG-0005 |
| Session-log open | 24 | Creates and checks the core schema before exposing the log. | ADR-SAG-0023 |
| Read authorization and version checks | 32 | Denies write-capable operations and verifies expected versions. | ADR-SAG-0023 |
| Read transactions | 29 | Reads under a single snapshot across version checks and query execution. | ADR-SAG-0023 |
| Reader opening | 24 | Opens the read-only SQLite connection and installs its authorizer. | ADR-SAG-0023 |
| **Total** | **686** | | |

The held F7–F9 decisions are the concrete remaining opportunities. This review does not claim the remaining implementation is minimal; it retains the transaction, lock and public error contracts while those decisions are open.
