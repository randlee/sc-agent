# sc-agent-py size review

Consumer: Rand, reviewing the 900-line crate limit. Delete this note once the crate fits or the owner replaces the limit. The review began at 1,260 production lines; after removing the run-ID cache it has **1,258**, 358 over the unchanged limit. Counts below use sc-lint's production-line classifier and exclude test code and the configured constants file.

The ordered review found these candidates and dispositions:

1. **First check:** `Live.run_id` duplicated the ID already owned by `Run`; removed, with a repeated-read test. Kept error/value conversion and cancellation helpers because ADR-SAG-0019 decisions 5 and 14 require the Python envelope and signal behavior.
2. **Duplication:** Kept logger extraction (F4) to preserve its documented error IDs (ADR-SAG-0021); kept binder (F6) to preserve tool-specific error envelopes (REQ-SAG-0002); kept record and answer mirrors (F10) to preserve documented Python names and shapes (ADR-SAG-0019 decision 1). A replacement design must preserve these contracts before the copies can be removed. Shared composition, event logging, registration and clock code were already moved during that cleanup.
3. **Dependency-provided:** Kept the declarative registration list because the shared `register_function`, `SendEffects::with_wait`, and SQLite `Context::new` APIs do not replace wheel registration (ADR-SAG-0005, ADR-SAG-0019).
4. **Dead code:** Removed the unshipped decidr Python copies and unused `ulid` dependency in agt-f7qv. Kept provider/doctor/validation/request-digest exports under the F17 Hold recorded by agt-pp2w; absence of a record alone does not authorize removing a public export.

| Feature | Production lines | What it does and why it stays | Source |
| --- | ---: | --- | --- |
| Imports | 26 | Dependencies required by the binding rows below. | ADR-SAG-0019 |
| Error and value conversion | 26 | Converts Python values and reports typed error envelopes. | ADR-SAG-0019 decision 5; REQ-SAG-0002 |
| Logger extraction, F4 held | 12 | Preserves existing invalid-handle IDs and borrowed/default logger behavior until F4 is resolved. | ADR-SAG-0021; Rand 2026-12-02, `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md` |
| Argument binder, F6 held | 55 | Preserves method argument-error envelopes; direct PyO3 binding raises instead. | REQ-SAG-0002; Rand 2026-12-02, `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md` |
| Callback handling | 39 | Runs callbacks and retains callback errors alongside prior outcomes. | ADR-SAG-0019 decision 14 |
| Interrupt handling | 25 | Checks Python signals during native waits so cancellation reaches the run. | ADR-SAG-0019 decision 14; Rand 2026-12-02, `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md` F18 |
| Logger API | 42 | Exposes logger, log and flush to Python. | ADR-SAG-0019 decision 1; ADR-SAG-0021 |
| Digest | 13 | Exposes the documented request digest. | ADR-SAG-0019 decision 1 |
| Typed-answer conversion | 14 | Returns typed Python answers. | ADR-SAG-0019 decision 1 |
| Validation and request digest, F17 held | 26 | Existing public exports remain pending the F17 decision. | agt-pp2w (F17 Hold) |
| Categories | 13 | Exposes error categories for callers. | REQ-SAG-0017; ADR-SAG-0019 decision 6 |
| Run and callbacks | 306 | Provides the context-managed run, injected effects, sends, batch and cancellation. | ADR-SAG-0019 decisions 7, 8 and 14; REQ-SAG-0702; REQ-SAG-0711 |
| Provider catalog and keys | 23 | Supports the documented provider-keys API; catalog is also shared with models. | ADR-SAG-0019 decision 1 |
| Models and doctor, F17 held | 25 | Existing Python model and doctor exports remain pending F17. | agt-pp2w (F17 Hold) |
| Database and reader | 362 | Preserves the wheel's shared-store write and read APIs; the concrete SQLite edge is exception X1 until the store port exists. | ADR-SAG-0023; arch-ai exception X1, 2026-12-02, `/Users/randlee/github/sc-agent/.sc/hexide/exception.yaml` |
| Record mirrors, F10 held | 124 | Preserves frozen Python record getters and nested/flattened shapes pending a schema-binding design. | ADR-SAG-0019 decision 1; Rand 2026-12-02, `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md` |
| Answer mirrors, F10 held | 72 | Preserves the Python answer variants, attributes, equality and representation pending that design. | ADR-SAG-0019 decision 1; Rand 2026-12-02, `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md` |
| Function and class registration | 38 | Registers the existing public API and applies wheel-specific error relabeling. | ADR-SAG-0019 decision 1 |
| Wheel assembly (`src/lib.rs`) | 17 | Registers decidr and sitr in the wheel. | ADR-SAG-0005; ADR-SAG-0019 |
| **Total** | **1,258** | | |

The held items are the concrete next opportunities to reduce the crate. This review does not establish that every remaining line is minimal; it preserves the current Python names, error IDs and behavior until those decisions are made.
