# sc-agent-types size review

Consumer: Rand, reviewing the 1,060-line crate limit. Delete this note when the crate fits or the owner replaces that limit. At review start the crate had 1,270 production lines; after consolidating the cache response decoder it had 1,225. Removal of `SendContext` in agt-ylsq and the F9 changes in agt-0btx and convergence cuts in agt-6cnr and derived Category serialization in agt-y4l20 brought it to **1,189**, 129 above the unchanged limit. Counts below use sc-lint's production-line classifier, excluding test code and the configured constants file.

Ordered review:

1. **First check:** the cache decoder's separate column-by-column parsing repeated the existing single-record decoder. Removed that path by returning a JSON response record from the cache query. The SQL preserves SQL NULL versus JSON `null` for usage; the latter is decoded explicitly. Malformed cached JSON retains `log.sqlite_schema`, but its detail text can now say `column record`; this one observable change was approved by ai-lead on 2026-12-02 (recorded in `bd show agt-w2jz` notes). Existing session/run decoders and tests remain.
2. **Duplication:** `end_run_once` reuses the existing cancellation lock mapping; `RuntimeParts::end_run` is only called by it, but its visibility and relocation are part of held F4. Unused `ProviderName` constructors and two unused exports were removed (agt-6cnr). `resend` and its helpers are held F3; `ResendState.provider` was removed, `classify` made private, and `Target::new` replaces the optional-key lookup closure under F9 (Rand 2026-12-02, `/Users/randlee/.config/atm/share/sc-ai/rulings-0906.md`); `decision_llm_request` is held F12; F3, F4 and F12 remain pending architecture decisions. `Cancel::wait` and `CancelWait::wait` differ in return contract (unit versus cancellation boolean); `recv` and `recv_timeout` differ in timeout result and both recheck cancellation, so unifying them by simple substitution would change behavior. Source: REQ-SAG-0601; Rand 2026-12-02, `.sc/size-ledger/review-97209e94/CLEANUP.md`.
3. **Dependency-provided:** The cache query now uses SQLite JSON construction plus serde, the same decoding approach used by session/run records, and preserves the existing distinction between absent and JSON-null usage (no record). `request_digest` already delegates hashing to sc-sha (no record for this implementation choice). `Category` now derives serde with snake-case names, retaining the same serialized strings (REQ-SAG-0017). Deriving `Error` serialization instead would change omitted optional fields and the combined cause message; these remain under REQ-SAG-0002.
4. **Dead code:** `next_delay` was removed in `agt-f7qv`; `response_from`, `optional_text`, `integer`, `json_cell`, `json`, and `optional_json` were removed with the cache decoder after checking their callers. The public-symbol lexical audit in `agt-f7qv` found no further proven unused item in this crate. Error-ID row removal is held F2 (Rand 2026-12-02, `.sc/size-ledger/review-97209e94/CLEANUP.md`). `cargo shear` on this review reported an unrelated unused `decidr` dependency, which was reported to ai-lead; it did not identify an unused types dependency.

| Feature | Production lines | What it does and why it stays | Source |
| --- | ---: | --- | --- |
| Errors and categories | 189 | Builds, displays and serializes typed errors and categories; consumers need stable IDs. | REQ-SAG-0002; REQ-SAG-0017; ADR-SAG-0019 decision 6 |
| Names | 49 | Validates slugs and holds provider names. | REQ-SAG-0004 for slugs; no record for provider names |
| Digests and default prompt | 29 | Computes request/question digests and supplies the default prompt. | No record for the hashing implementation or default prompt; ADR-SAG-0019 decision 1 names the request digest API |
| Send and authentication contracts | 48 | Describes authentication and safe destinations. | REQ-SAG-0013 |
| Target | 30 | Holds the preflight-checked endpoint and key without exposing them to other operations. | REQ-SAG-0013; Rand 2026-12-02, `.sc/size-ledger/review-97209e94/CLEANUP.md` |
| Request and wire contracts | 68 | Defines provider request, reply and decision/LLM ports. | REQ-SAG-0612; ADR-SAG-0004 |
| Provider and retry types | 51 | Defines selected response categories and retry settings used by the sender. | REQ-SAG-0601; REQ-SAG-0611 |
| Resend state | 6 | Carries cancellation, attempts, shared holdoffs and timeout. | REQ-SAG-0601; Rand 2026-12-02, `.sc/size-ledger/review-97209e94/CLEANUP.md` |
| Effects and selection | 29 | Defines injectable sender/wait/clock effects and wire selection values. | REQ-SAG-0711; ADR-SAG-0004 |
| Run and session contracts | 83 | Defines run identity, runtime parts, row queries and session ports. | ADR-SAG-0019 decision 14; ADR-SAG-0023 |
| Cancellation | 109 | Coordinates waiters, receiver cancellation and lock acquisition. | REQ-SAG-0601; ADR-SAG-0019 decision 14 |
| Context and answer schema | 54 | Adds failure context and builds requested answer shapes. | REQ-SAG-0002; REQ-SAG-0901 |
| Holdoffs and exchange types | 28 | Shares provider holdoffs and records send exchanges. | REQ-SAG-0601; ADR-SAG-0023 |
| RuntimeParts implementation, F4 held | 110 | Resolves and sends, records sessions, and closes runs; relocation remains held. | ADR-SAG-0004; Rand 2026-12-02, `.sc/size-ledger/review-97209e94/CLEANUP.md` |
| Virtual clock and backoff | 59 | Computes retry delays and advances an injected wait clock only after success. | REQ-SAG-0601; REQ-SAG-0711 |
| Response parsing | 44 | Parses model lists and provider response bodies. | REQ-SAG-0612 |
| Decision-to-LLM mapping, F12 held | 22 | Translates the selected decision request into LLM request form. | REQ-SAG-0901; Rand 2026-12-02, `.sc/size-ledger/review-97209e94/CLEANUP.md` |
| Response classification | 22 | Maps provider replies to retry categories. | REQ-SAG-0601; Rand 2026-12-02, `.sc/size-ledger/review-97209e94/CLEANUP.md` |
| Retry orchestration, F3 held | 112 | Handles retry, shared holdoffs and cancellation; relocation remains held. | REQ-SAG-0601; Rand 2026-12-02, `.sc/size-ledger/review-97209e94/CLEANUP.md` |
| Record decoding | 47 | Decodes response/session/run records and returns typed schema errors. | ADR-SAG-0023; REQ-SAG-0002 |
| **Total** | **1,189** | | |

The held F2–F4 and F12 decisions are the concrete next opportunities for reduction. This review does not claim every remaining line is minimal; removing or moving those areas now would cross an explicit hold or change supported error and retry behavior.

The cancellation signal uses one wake mechanism: dropping its crossbeam sender disconnects the receiver; `CancelWait::wait` and `Cancel::recv`/`recv_timeout` wait on that receiver. The mutex protects sender ownership and is not another wake mechanism. F9 and cancellation reviewed under Rand 2026-12-02, `/Users/randlee/.config/atm/share/sc-ai/rulings-0906.md`; no additional rewrite was made.
