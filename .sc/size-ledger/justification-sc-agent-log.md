# sc-agent-log size justification

Production lines measured by sc-lint: 356 before, 338 after. The approved limit is 320. The crate remains 18 lines over.

| Feature | Source lines¹ | What the code does | Source |
| --- | ---: | --- | --- |
| Imports and feature selection | 14 | Connects the Rust logger and feature-gated Python bindings to their shared types. | ADR-SAG-0004 |
| Event writers | 28 | Stamps event identity, protects wheel-owned fields, and writes structured failures. | REQ-SAG-0003, REQ-SAG-0005 |
| Repository identity | 76 | Finds the worktree and origin, normalizes the origin, and derives a local identity when there is no origin. | ADR-SAG-0021, ADR-SAG-0023 |
| Log root and logger initialization | 24 | Resolves the injected environment snapshot and opens the tool logger. | ADR-SAG-0021, Rand SITR-4 ruling relayed 2026-12-02 |
| Rust response lifecycle | 46 | Logs failure, flushes and closes owned loggers, and preserves the earliest failure when cleanup also fails. | REQ-SAG-0016, Rand SITR-4 ruling relayed 2026-12-02 |
| Python registration | 42 | Registers logger and function wrappers and turns invalid arguments into tool-specific result envelopes. | REQ-SAG-0002, Rand SITR-1 ruling relayed 2026-12-02 |
| Python logger and response lifecycle | 53 | Uses the supplied or default logger and preserves the original error when logger selection also fails. | REQ-SAG-0002, REQ-SAG-0016 |
| Python result conversion | 55 | Loads JSON, preserves the payload and diagnostic if loading fails, and applies the wheel's error namespace. | REQ-SAG-0002, REQ-SAG-0016 |

¹ Feature figures count nonblank, noncomment source lines in each region. The crate total is the authoritative sc-lint count.

Removed the temporary typed error and JSON envelope rewrites from the Python result-loader fallback, shared tool logger creation and error reporting, and removed an event-map clone and redundant branch. The remaining Rust and Python paths have callers. The Python error fallback constructs its own envelope because the JSON loader has already failed. Reducing the remaining gap would require moving repository discovery or changing a caller-facing responsibility.
