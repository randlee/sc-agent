# sc-agent-py size review

Consumer: Rand, reviewing the 900-line crate limit. Delete this note once the crate fits or the owner replaces the limit. The review began and ends at **1,260 production lines**, 360 over the unchanged limit. A two-line run-ID cache reduction is prepared but not yet committed because another agent is editing the same file; its separate handoff is pending. Counts below use sc-lint's production-line classifier and exclude test code and the configured constants file.

The ordered review found these candidates:

1. **First check:** `Live.run_id` duplicates the ID already owned by `Run`; a removal and repeated-read test are prepared but not yet committed. The error/value conversion and cancellation helpers remain because the Python envelope and signal behavior are required by ADR-SAG-0019 decisions 5 and 14.
2. **Duplication:** logger extraction (F4) differs in error IDs from the shared helper; binder (F6) must preserve error envelopes; record and answer mirrors (F10) differ from the underlying Rust shapes. All three remain held for arch-ai as directed in the `agt-pp2w` rulings. Shared composition, event logging, registration and clock code were already moved during that cleanup.
3. **Dependency-provided:** the wheel already calls shared `register_function`, `SendEffects::with_wait`, and SQLite `Context::new`; the remaining declarative registration list is not duplicate wrapper logic. See Rand 2026-12-02 cleanup plan at `.sc/size-ledger/review-97209e94/CLEANUP.md` and the lead's F12 ruling.
4. **Dead code:** the unshipped decidr Python copies and unused `ulid` dependency were deleted in `agt-f7qv`. Provider/doctor/validation/request-digest exports remain under F17 hold; absence of a record is not enough to remove a public export.

| Feature | Production lines | What it does and why it stays | Source |
| --- | ---: | --- | --- |
| Imports | 26 | Dependencies required by the binding rows below. | ADR-SAG-0019 |
| Error and value conversion | 26 | Converts Python values and reports typed error envelopes. | ADR-SAG-0019 decision 5; REQ-SAG-0002 |
| Logger extraction, F4 held | 12 | Preserves existing invalid-handle IDs and borrowed/default logger behavior until F4 is resolved. | ADR-SAG-0021; `.sc/size-ledger/review-97209e94/CLEANUP.md`, Rand 2026-12-02 |
| Argument binder, F6 held | 55 | Preserves method argument-error envelopes; direct PyO3 binding raises instead. | REQ-SAG-0002; `.sc/size-ledger/review-97209e94/CLEANUP.md`, Rand 2026-12-02 |
| Callback handling | 39 | Runs callbacks and retains callback errors alongside prior outcomes. | ADR-SAG-0019 decision 14 |
| Interrupt handling | 25 | Checks Python signals during native waits so cancellation reaches the run. | ADR-SAG-0019 decision 14; Rand 2026-12-02, `.sc/size-ledger/review-97209e94/CLEANUP.md` F18 |
| Logger API | 42 | Exposes logger, log and flush to Python. | ADR-SAG-0019 decision 1; ADR-SAG-0021 |
| Digest | 13 | Exposes the documented request digest. | ADR-SAG-0019 decision 1 |
| Typed-answer conversion | 14 | Returns typed Python answers. | ADR-SAG-0019 decision 1 |
| Validation and request digest, F17 held | 26 | Existing public exports remain pending the F17 decision. | no record |
| Categories | 13 | Exposes error categories for callers. | REQ-SAG-0017; ADR-SAG-0019 decision 6 |
| Run and callbacks | 308 | Provides the context-managed run, injected effects, sends, batch and cancellation. | ADR-SAG-0019 decisions 7, 8 and 14; REQ-SAG-0702; REQ-SAG-0711 |
| Provider catalog and keys | 23 | Supports the documented provider-keys API; catalog is also shared with models. | ADR-SAG-0019 decision 1 |
| Models and doctor, F17 held | 25 | Existing Python model and doctor exports remain pending F17. | no record |
| Database and reader | 362 | Preserves the wheel's shared-store write and read APIs; the concrete SQLite edge is exception X1 until the store port exists. | ADR-SAG-0023; arch-ai exception X1, 2026-12-02, `.sc/hexide/exception.yaml` |
| Record mirrors, F10 held | 124 | Preserves frozen Python record getters and nested/flattened shapes pending a schema-binding design. | ADR-SAG-0019 decision 1; `.sc/size-ledger/review-97209e94/CLEANUP.md`, Rand 2026-12-02 |
| Answer mirrors, F10 held | 72 | Preserves the Python answer variants, attributes, equality and representation pending that design. | ADR-SAG-0019 decision 1; `.sc/size-ledger/review-97209e94/CLEANUP.md`, Rand 2026-12-02 |
| Function and class registration | 38 | Registers the existing public API and applies wheel-specific error relabeling. | ADR-SAG-0019 decision 1 |
| Wheel assembly (`src/lib.rs`) | 17 | Registers decidr and sitr in the wheel. | ADR-SAG-0005; ADR-SAG-0019 |
| **Total** | **1,260** | | |

The held items are the concrete next opportunities to reduce the crate. This review does not establish that every remaining line is minimal; it preserves the current Python names, error IDs and behavior until those decisions are made.
