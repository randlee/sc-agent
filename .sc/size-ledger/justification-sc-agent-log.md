# sc-agent-log size justification

sc-lint production lines: 356 before, 338 after. The approved limit is 320. The remaining gap is 18.

The dated SITR rulings below are in /Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md (Rand, 2026-12-02 at 01:31).

## Ordered review

1. **First check.** Kept repository identity and log-root inputs because session rows require stable repository identity (REQ-SAG-0004, ADR-SAG-0023) and the entry-point logger requires configured location and ownership (REQ-SAG-0003, ADR-SAG-0021). Removed the redundant Git-origin branch and moved the supplied event map rather than cloning it.
2. **Duplication.** Removed repeated name validation, root resolution, event-path handling, and owned-versus-borrowed cleanup by sharing those helpers. Kept separate public Rust and Python entry points because the wheel extracts its logger handle and translates its envelope (REQ-SAG-0008, REQ-SAG-0002, Rand 2026-12-02, /Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/http-sitr.json (SITR-4)).
3. **Dependency-provided work.** Kept the fallback envelope construction because Python's JSON loader cannot be reused after it fails. Serde/logger provide event decoding and transport; normal Python conversion uses the Python loader. The fallback builds one envelope with stable serde map ordering across dependency feature sets before creating Python dictionaries (REQ-SAG-0002, REQ-SAG-0016).
4. **Dead code.** Removed the temporary typed logger error and subsequent envelope rewrites from the result-loader fallback. Kept logger registration, event writing, repository functions, and lifecycle helpers because their cited records require those production behaviors.

## Retained code

| Feature | Source lines¹ | Why it stays | Source |
| --- | ---: | --- | --- |
| Imports and feature selection | 14 | Connects the Rust logger and feature-gated Python bindings to their shared types. | ADR-SAG-0004 |
| Event writers | 28 | Stamps event identity, protects wheel-owned fields, and writes structured failures. | REQ-SAG-0002, REQ-SAG-0016, ADR-SAG-0021 |
| Repository identity | 76 | Finds the worktree and origin, normalizes the origin, and derives a local identity when there is no origin. | REQ-SAG-0004, ADR-SAG-0023 |
| Log root and logger initialization | 24 | Resolves the injected environment snapshot and opens the tool logger. | REQ-SAG-0003, ADR-SAG-0021, Rand 2026-12-02, /Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/http-sitr.json (SITR-4) |
| Rust response lifecycle | 46 | Logs failures, flushes and closes owned loggers, and preserves the earliest failure when cleanup also fails. | REQ-SAG-0016, Rand 2026-12-02, /Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/http-sitr.json (SITR-4) |
| Python registration | 42 | Registers logger and function wrappers and turns invalid arguments into tool-specific result envelopes. | REQ-SAG-0002, Rand 2026-12-02, /Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/http-sitr.json (SITR-1) |
| Python logger and response lifecycle | 53 | Uses supplied or default loggers and preserves the original error when logger selection also fails. | REQ-SAG-0002, REQ-SAG-0008, REQ-SAG-0016 |
| Python result conversion | 55 | Loads JSON, preserves the payload and diagnostic if loading fails, and applies the wheel’s error namespace. | REQ-SAG-0002, REQ-SAG-0016 |

¹ Rows count nonblank, noncomment source lines. The authoritative sc-lint total is 338.
