# sc-agent-http size justification

Production lines measured by sc-lint: 329 before, 311 after. The approved limit is 220. The crate remains 91 lines over.

| Feature | Source lines¹ | What the code does | Source |
| --- | ---: | --- | --- |
| HTTP errors and response classification | 25 | Preserves network and cancellation IDs, timeout classification, and operation-specific error context. | ADR-SAG-0004, REQ-SAG-0016, REQ-SAG-0017 |
| Request preparation and transport | 85 | Applies caller preflight, constructs the request, uses the environment proxy, disables redirects, preserves HTTP statuses, and reads the response with one deadline. | ADR-SAG-0004, REQ-SAG-0013, Rand proxy ruling relayed 2026-12-02 |
| Credential redaction | 93 | Covers response bodies, headers, and errors, including encoded credential forms. | HTTP-5 hold relayed 2026-12-02 |
| Worker and cancellation paths | 103 | Wakes production sends through the cancellation channel and preserves callback-based send_once while HTTP-2 is held. | REQ-SAG-0010, HTTP-2 compatibility ruling relayed 2026-12-02 |
| Imports and timing constant | 8 | Imports transport dependencies and names the legacy callback check interval. | No separate record |

¹ Feature figures count nonblank, noncomment source lines in each region. The crate total is the authoritative sc-lint count.

Removed the duplicate sender type, repeated worker receiver type signatures, a boxed closure around a thread spawn, and nested error and reply matches. The remaining code performs the transport, protects credential-bearing output, and preserves both cancellation interfaces. Reaching the limit requires a decision on those compatibility and redaction boundaries, or a new shared transport seam with an approved owner.
