# sc-agent-sqlite size review

Consumer: Rand, reviewing the 640-line crate limit. Delete this note once the crate fits or the owner replaces that limit. The review began at 704 production lines and now has **656**, 16 over the unchanged limit. Counts use sc-lint's production-line classifier and exclude test code.

The ordered review found these candidates:

1. **First check:** `Db::query_rows_inner` accepted a deadline and read-only flag that its only two callers always supplied as `ctx.deadline` and `true`; removed that layer and made both use `query_rows`. The version read uses `query_row(...).optional()` because owner is a primary key; the successful version insert no longer checks an invariant row count (agt-lnzo). F7 removes the 60-second session-log operation limit (Rand 2026-12-02, `/Users/randlee/.config/atm/share/sc-ai/rulings-0906.md`); explicit caller deadlines and the five-second lock cap remain. Representing absent deadlines and preserving explicit deadlines adds 10 lines overall (646 to 656). The redundant `end` parameter was removed in agt-klk3 in favor of `ctx.deadline`, and `sql_error` now calls the existing cancellation/deadline check. The one-call `read_rows` wrapper was inlined into the reader's existing read transaction, and the one-call `optional_json` wrapper into response encoding. The existing read-only, cancellation, version-snapshot and nullable-column tests are unchanged.
2. **Duplication:** `with_context` remains as the shared cancellation-context wrapper; F7 removed its operation limit. The per-step upgrade path and version re-read are F8 held. The reader and writer transaction code looks similar, but the reader uses a read transaction with an authorizer and rolls it back, while the writer requires an immediate transaction and commits or reports rollback failure; merging them would change existing behavior (no record for the rollback diagnostic). ADR-SAG-0023 specifies atomic successful writes and a separate read-only reader. The reader's `open_reader` is used by the deterministic snapshot test, which replaces the authorizer to interpose the version change; it stays to preserve that test.
3. **Dependency-provided:** both query paths already use rusqlite through the shared `rows` function and `serde_json` for the wire values. Reader parameter conversion uses `bind`, while the writer uses `params` to add parameter-index detail; swapping to `params` would change reader error messages (F10 was optional). The busy handler retries a file lock held by another connection: SQLite unlock notification applies only to shared-cache locks, while the owned cancellation signal wakes the wait immediately. The 50 ms retry interval and five-second cap stay under the arch-ai 2026-12-02 03:12 ruling (arch-ai message `01M8V77ZS0D6KXJKTYWRK8VDMK`; `/Users/randlee/.config/atm/share/sc-ai/rulings-0312.md`). The private handler accepts timing parameters so the cancellation test can remove the real retry and cap windows; production passes the five-second and 50 ms constants (QA agt-0bl1). The busy-handler/executor replacement by an external crate is F9 held. Sources: ADR-SAG-0023; Rand 2026-12-02, `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md`.
4. **Dead code:** the unused public-wrapper review in `agt-f7qv` found no additional proven SQLite deletion. `cargo-shear` found an unrelated decidr dependency and no SQLite dependency candidate. Schema registration and upgrade code remain because they have production callers and tests, not merely test-only references.

| Feature | Production lines | What it does and why it stays | Source |
| --- | ---: | --- | --- |
| Imports and store contracts | 54 | Defines the store statements, cancellable context, schema descriptions and database handle. | ADR-SAG-0023 (database API and cancellable wait); no record for the internal context shape |
| Cancellation and lock handling | 59 | Bounds SQLite busy waiting and maps cancellation and lock failures. | ADR-SAG-0023 (five-second cancellable lock wait) |
| SQLite value conversion | 48 | Binds supported scalar values and refuses unsupported results without fabricating values. | No record for conversion details |
| Version mismatch helper | 11 | Reports the owner and expected/stored schema version. | ADR-SAG-0023 |
| Upgrade path, F8 held | 19 | Checks that the requested version has a complete ordered path before writes. | ADR-SAG-0023; Rand 2026-12-02, `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md` |
| Stored-version read | 14 | Reads and validates the owner version for writers and readers. | ADR-SAG-0023 |
| SQL execution and rows | 47 | Executes statements and converts query results; both read paths share the row executor. | ADR-SAG-0023 (generic execute/query and read-only port); no record for the shared executor |
| Database open and queries | 47 | Opens WAL/foreign-key stores and provides read-only and atomic execution APIs. | ADR-SAG-0023 |
| Schema registration | 32 | Creates the version catalog and registers a new owner's tables and version. | ADR-SAG-0023 |
| Upgrade execution, F8 held | 36 | Applies each complete-path upgrade with an atomic version update. | ADR-SAG-0023; Rand 2026-12-02, `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md` |
| Atomic transactions | 35 | Commits successful writes and retains the original error when rollback fails. | ADR-SAG-0023 (atomic writes); no record for rollback diagnostics |
| Log adapter imports | 23 | Imports the shared contracts and SQLite components needed by the adapter. | No record |
| Operation context | 7 | Invokes a session-log operation with cancellation and no overall deadline. | F7: Rand 2026-12-02, `/Users/randlee/.config/atm/share/sc-ai/rulings-0906.md` |
| Log statement encoding | 44 | Encodes messages, responses and run entries for the store. | ADR-SAG-0023 (table fields and writes); no record for encoding helpers |
| Log writes and cache reads | 73 | Writes successful exchanges and returns the newest matching cached response. | ADR-SAG-0023; REQ-SAG-0005 |
| Session-log open | 24 | Creates and checks the core schema before exposing the log. | ADR-SAG-0023 |
| Read authorization and version checks | 31 | Denies write-capable operations and verifies expected versions. | ADR-SAG-0023 |
| Read transactions | 28 | Reads under a single snapshot across version checks and query execution. | No record for snapshot mechanism; ADR-SAG-0023 requires checking versions before querying |
| Reader opening | 24 | Opens the read-only SQLite connection and installs its authorizer. | ADR-SAG-0023 |
| **Total** | **656** | | |

Row counts are disjoint source-order ranges: `lib.rs` 1–80, 81–143, 144–191, 192–203, 204–222, 223–236, 237–283, 284–363, 364–403, 404–439, 440–475; `log.rs` 1–25, 26–32, 33–77, 78–151, 152–182, 183–214, 215–250, 251–275.

The held F8–F9 decisions are the concrete remaining opportunities. This review does not claim the remaining implementation is minimal; it retains the transaction, lock and public error contracts while those decisions are open.
