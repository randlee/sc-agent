# sc-agent-http size justification

sc-lint production lines: 329 before agt-ct07, 311 after agt-ct07, and 311 after agt-pwh8. The approved limit is 220. The remaining gap is 91.

The dated rulings below are in /Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md (Rand, 2026-12-02).

## Ordered review

1. **First check.** Kept endpoint and auth attachment in `prepare` because only the transport can read the preflight `Target` for a send (REQ-SAG-0013, ADR-SAG-0004). Kept checked-deadline validation before starting a worker because oversized durations return a typed `http.network` error (REQ-SAG-0013, REQ-SAG-0016).
2. **Duplication.** Removed the duplicate `SendFn` alias, repeated receiver signatures, nested failure/success matches, and second empty-key check. Kept the two header-name redaction branches because A5-12 (docs/plans/phase-a/gate-items/a-5.txt) and HTTP-5 (Rand 2026-12-02, /Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md) constrain their behavior: one replaces a literal credential after header-name case normalization, and the other redacts encoded variants while preserving surrounding text.
3. **Dependency-provided work.** Considered `post().send_json()` and kept compact request bytes and one builder under HTTP-7 (/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/http-sitr.json:65–71; Rand 2026-12-02 Do, /Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md): `send_json()` uses pretty JSON, sets a content type, and separate GET/POST paths would duplicate headers. The ureq `json` feature remains necessary: `transport` constructs `ureq::Error::Json` (crates/sc-agent-http/src/lib.rs:177), a variant gated by that feature in ureq 3.5.2 `src/error.rs`. ureq already provides pooling, proxy filtering, timeouts, request building, and body reads. HTTP-5 keeps encoded-variant redaction until lookup rejects unsupported key characters (Rand 2026-12-02, /Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md); simplification is outside this bead.
4. **Dead code.** Removed the worker closure box. Kept the legacy callback dispatcher and scripted tests under HTTP-2 Hold (Rand 2026-12-02, /Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md) because its callback reports a Boolean without a wake channel. Production sends use `Cancel::recv` and do not use that dispatcher.

## Retained code

| Feature | Source lines¹ | Why it stays | Source |
| --- | ---: | --- | --- |
| Imports | 7 | Names the crate interfaces. | No record |
| Error classification and context | 24 | Keeps network, cancellation and timeout outcomes distinct and preserves the failed operation in each diagnostic. | ADR-SAG-0004, REQ-SAG-0016, REQ-SAG-0017 |
| Agent policy, lines 38–44 | 7 | Statuses reach the caller intact, redirects remain disabled, and the agent takes the environment proxy configuration. | ADR-SAG-0004, HTTP-4 and HTTP-6 (Rand 2026-12-02, /Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md) |
| Prepared endpoint, auth and body, lines 120–149 | 30 | Resolves the caller’s target, attaches its credential, and owns the inputs for a worker whose lifetime may extend beyond cancellation. | REQ-SAG-0013, ADR-SAG-0004 |
| Method and HTTP entity, lines 170–179 | 10 | Selects the two supported methods, preserves the empty GET body, and serializes compact POST JSON. | HTTP-7 (/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/http-sitr.json:65–71; Rand 2026-12-02 Do, /Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md) |
| Request construction, lines 180–188 | 9 | Uses one builder and headers loop for both methods, preserving typed errors for invalid requests. | HTTP-7 (/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/http-sitr.json:65–71; Rand 2026-12-02 Do, /Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md), REQ-SAG-0016 |
| Deadline and send, lines 189–193 | 5 | Applies each send’s full timeout to the reused agent and maps the send failure. | HTTP-6 and HTTP-7 (/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/http-sitr.json:65–71; Rand 2026-12-02 Do, /Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md), REQ-SAG-0013 |
| Status and header extraction, lines 194–204 | 11 | Preserves the status and converts header bytes lossily for the shared reply. | ADR-SAG-0004 |
| Body read and reply, lines 205–217 | 13 | Reads text lossily while retaining the read error boundary, then assembles the reply under redaction. | ADR-SAG-0004, REQ-SAG-0016 |
| Credential redaction | 91 | Protects response bodies, headers, errors and structured causes. Encoded and case-folded cases retain their tests until the lookup constraint lands. | Phase-A gate A5-12, docs/plans/phase-a/gate-items/a-5.txt:20. HTTP-5 (Rand 2026-12-02, /Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md) |
| Production worker and shared startup | 59 | Starts work on an owned thread, checks deadline and cancellation before dispatch, and waits through `Cancel::recv`. | HTTP-1 (Rand 2026-12-02, /Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md), REQ-SAG-0010 |
| Held legacy poll path | 45 | Keeps `send_once`, `dispatch`, `wait_with` and `CANCELLATION_CHECK_INTERVAL` for callback-based compatibility. Its scripted tests are retained and excluded from production counts. | HTTP-2 Hold (Rand 2026-12-02, /Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md) |

¹ Rows use the sc-lint production-line classifier. Error classification covers lines 13–37 (24); redaction covers lines 45–118 and 150–169 (72 + 19 = 91). The disjoint rows total 311.
