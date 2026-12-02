# sc-agent-http size justification

sc-lint production lines: 329 before agt-ct07, 311 after agt-ct07, and 311 after agt-pwh8. The approved limit is 220. The remaining gap is 91.

The dated rulings below are in /Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md (Rand, 2026-12-02).

## Ordered review

1. **First check.** Keep endpoint and auth attachment in `prepare` because the transport is the only layer that can read the preflight `Target` for a send (REQ-SAG-0013, ADR-SAG-0004). Keep the checked deadline before starting a worker because oversized durations return a typed `http.network` error (REQ-SAG-0013, REQ-SAG-0016).
2. **Duplication.** Removed the duplicate `SendFn` alias, repeated receiver signatures, nested failure and success matches, and the second empty-key check. The only production redaction input is `Prepared::key`, already filtered during preparation. The header-name branches serve two distinct cases. The ASCII-insensitive branch detects a literal credential after HTTP header case normalization and replaces the entire name. The other branch searches encoded variants and preserves the remaining name text. Phase-A gate A5-12 and the HTTP-5 sequence below constrain both.
3. **Dependency-provided work.** ureq already supplies agent pooling, proxy filtering, timeouts, the request builder, and body reads. The `post().send_json()` shortcut would restore separate GET and POST header paths, and ureq 3.5.2 implements it with `SendBody::from_json`, which uses pretty JSON and supplies `application/json; charset=utf-8`. Its public `SendBody::from_json` would make the same changes even with `Agent::run`. Keep compact bytes, the caller’s headers and one builder as approved for HTTP-7 at 01:31. HTTP-5 keeps variant generation until lookup rejects unsupported characters under the 01:35 ruling. Its simplified redaction is outside this bead.
4. **Dead code.** Removed the worker closure box. The legacy callback dispatcher and its scripted tests remain under HTTP-2 Hold (01:31). Its callback supplies a Boolean observation without a channel to wake a wait. Production sends already use `Cancel::recv` and do not use that dispatcher.

## Retained code

| Feature | Source lines¹ | Why it stays | Source |
| --- | ---: | --- | --- |
| Imports | 7 | Names the crate interfaces. | No record |
| Error classification and context | 25 | Keeps network, cancellation and timeout outcomes distinct and preserves the failed operation in each diagnostic. | ADR-SAG-0004, REQ-SAG-0016, REQ-SAG-0017 |
| Agent policy, lines 38–44 | 7 | Statuses reach the caller intact, redirects remain disabled, and the agent takes the environment proxy configuration. | ADR-SAG-0004, HTTP-4 and HTTP-6 ruling at 01:31 |
| Prepared endpoint, auth and body, lines 120–149 | 30 | Resolves the caller’s target, attaches its credential, and owns the inputs for a worker whose lifetime may extend beyond cancellation. | REQ-SAG-0013, ADR-SAG-0004 |
| Method and HTTP entity, lines 170–179 | 10 | Selects the two supported methods, preserves the empty GET body, and serializes compact POST JSON. | HTTP-7 ruling at 01:31 |
| Request construction, lines 180–188 | 9 | Uses one builder and headers loop for both methods, preserving typed errors for invalid requests. | HTTP-7 ruling at 01:31, REQ-SAG-0016 |
| Deadline and send, lines 189–193 | 5 | Applies each send’s full timeout to the reused agent and maps the send failure. | HTTP-6 and HTTP-7 rulings at 01:31, REQ-SAG-0013 |
| Status and header extraction, lines 194–204 | 11 | Preserves the status and converts header bytes lossily for the shared reply. | ADR-SAG-0004 |
| Body read and reply, lines 205–217 | 13 | Reads text lossily while retaining the read error boundary, then assembles the reply under redaction. | ADR-SAG-0004, REQ-SAG-0016 |
| Credential redaction | 93 | Protects response bodies, headers, errors and structured causes. Encoded and case-folded cases retain their tests until the lookup constraint lands. | Phase-A gate A5-12, docs/plans/phase-a/gate-items/a-5.txt:20. HTTP-5 ruling at 01:35 |
| Production worker and shared startup | 59 | Starts work on an owned thread, checks deadline and cancellation before dispatch, and waits through `Cancel::recv`. | HTTP-1 ruling at 01:31, REQ-SAG-0010 |
| Held legacy poll path | 45 | Keeps `send_once`, `dispatch`, `wait_with` and `CANCELLATION_CHECK_INTERVAL` for callback-based compatibility. Its scripted tests are retained and excluded from production counts. | HTTP-2 Hold at 01:31 |

¹ Rows count nonblank, noncomment source lines. The authoritative sc-lint total is 311.
