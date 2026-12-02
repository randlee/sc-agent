# sc-agent-http size review

`sc-lint` measured 329 production lines before agt-ct07, 311 before agt-ylsq, and 192 after agt-ylsq. The approved limit is 220. The crate is 28 lines under it.

## Ordered review

1. **First check.** The transport prepares the endpoint and credentials from a caller-validated target and owns the worker inputs across cancellation (ADR-SAG-0004, REQ-SAG-0013). An unrepresentable deadline returns the existing `http.network` error before starting a worker (REQ-SAG-0016).
2. **Duplication.** HTTP-2 merged the standalone send into the reusable sender, which now has one dispatch path. HTTP-5 restricts credential lookup to ASCII letters, digits, hyphen, period, underscore and tilde. Each response field or error component now uses one literal replacement. HTTP response header names arrive lowercase, so the sender computes their match text once. The ruling is in `~/.config/atm/share/sc-ai/rulings-0300.md`, items 2–3.
3. **Dependency-provided work.** HTTP-1 uses the shared `Cancel::recv` wake channel. ureq supplies pooling, proxies, timeouts, request building and reads. HTTP-7 keeps compact POST bytes and one request builder because ureq's `send_json()` uses pretty JSON and adds a content type. The ureq `json` feature supplies the `ureq::Error::Json` variant used for serialization errors. See `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/http-sitr.json`, lines 65–71.
4. **Dead code.** Removed `send_once`, `SendContext`, the callback polling loop and the JSON and URL variant encoders. Channel-driven tests exercise the shared dispatch path, cancellation, disconnection and credential redaction.

## Retained code

| Feature | Lines in `src/lib.rs` | Production lines | Source |
| --- | --- | ---: | --- |
| Imports | 1–7 | 5 | No record |
| Error classification and operation context | 8–29 | 21 | ADR-SAG-0004, REQ-SAG-0016, REQ-SAG-0017 |
| Agent policy | 30–36 | 7 | HTTP-4, HTTP-6 in `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md` |
| Redaction of reply fields and error causes | 37–53, 84–98 | 29 | A5-12 in `docs/plans/phase-a/gate-items/a-5.txt`, HTTP-5 in `~/.config/atm/share/sc-ai/rulings-0300.md` |
| Owned endpoint, auth and body | 54–83 | 30 | REQ-SAG-0013, ADR-SAG-0004 |
| Compact request, deadline and response conversion | 99–146 | 48 | HTTP-7 in `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/http-sitr.json` lines 65–71, REQ-SAG-0016 |
| Worker start, cancellation, receive and agent reuse | 147–206 | 52 | REQ-SAG-0010, HTTP-1 and HTTP-2 in `~/.config/atm/share/sc-ai/rulings-0300.md` |
| **Total** | | **192** | |
