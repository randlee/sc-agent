# sc-agent-root size justification

Rand's limit is 760 production lines. The F10 move brought the crate from 691 to 872. agt-63ky reduced it to 860, and HTTP-5 brought it to 865. agt-itdu brought it to 861. agt-xid8 brought it to 858. agt-lfy3 brings it to 838 as measured by `sc-lint lint line-counts`, leaving 78 lines over the limit. Rand uses this note to review the remaining excess. Delete it when the crate fits the approved limit.

## Ordered review

1. **First check.** F10, F12 and F13 place credential lookup, run planning and doctor in this crate (Rand, 2026-12-02 at 02:15, `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md`). Moving those features back would reverse that decision. Runtime assembly keeps the SQLite and logger dependencies behind the composition root (ADR-SAG-0004, ADR-SAG-0021, ADR-SAG-0023). Hexide F4 is held pending architecture approval for a public logger export. F6 is declined because it would change `decidr.invalid_workers`.
2. **Duplication.** Run and doctor now share the endpoint preflight call. The value and source APIs share one credential validation path, and the OS account and credential lookups share one injected environment search. The planner reads the model from settings, finds the latest release without sorting or copying its date, and borrows selected rows. Run planning and doctor also use one timeout conversion with the same typed error. Doctor resolves each provider credential once, serializes only its provenance, and reuses the resolved value for the model probe after endpoint preflight (REQ-SAG-0401, REQ-SAG-0503, REQ-SAG-0812).
3. **Dependency-provided work.** The root calls the HTTP sender directly. Config supplies layered settings and provenance (ADR-SAG-0020), wire crates construct requests, and shared types enforce the credential destination before lookup (REQ-SAG-0812). Dotenvy supplies parsing, while the root selects the repository file, reads under the injected lookup order and redacts parse errors (REQ-SAG-0401). Keyring supplies the OS operation, and the shared cancellation primitive supplies the wait. The root still schedules the platform read and maps its outcomes. The private zero-duration path lets the test assert that an expired deadline starts no worker, using a controlled input and avoiding timing assumptions. Production supplies a 15-second timeout. Account selection reads the injected USER or USERNAME directly and maps a non-UTF-8 selected account to a keyring read error.
4. **Dead code.** Removed the unused `From<String>` implementation on `KeyringError` and made the test construct `KeyringError::Read` directly. The prior review removed the private HTTP forwarding wrapper, the separate OS keyring forwarding helper and the duplicate selected-model storage. Every remaining production helper participates in run assembly, doctor or credential lookup. Removed the unused public `model_ids` wrapper and the `Probe` export with arch-ai approval (2026-12-02, 03:12). Doctor calls the probe implementation through its existing send seam.

## Retained code

| Candidate | Production lines | Why it stays | Source |
| --- | ---: | --- | --- |
| Imports and exports | 39 | Connects shared types and dependencies and exposes the root entry points. | No record for the exact declarations. |
| Run settings, options and early validation | 113 | Applies caller overrides and retains the configuration and candidate rows before project or credential resolution. | ADR-SAG-0020, REQ-SAG-0021, REQ-SAG-0103 |
| Candidate ordering and fallback | 91 | Preserves newest-release ties, keyless preference, precedence between endpoint and key checks, and error context between keyed providers. | REQ-SAG-0102, REQ-SAG-0103, REQ-SAG-0812, REQ-SAG-0815. No record for the exact nested error context. |
| Timeout, system prompt and retry selection | 96 | Applies the run's timeout override, selects the configured defaults and resolves the requested or seeded prompt and retry overrides. | REQ-SAG-0013 for typed and validated timeouts, REQ-SAG-0702 for per-run overrides, and REQ-SAG-0601 for retry classes and exponential backoff. No record for the provider/model timeout fallback, prompt fallback, override precedence or the literal backoff defaults. |
| Dotenv path and error adaptation | 24 | Parses the repository-root file and reports parse location while withholding the offending contents. | REQ-SAG-0401 for the file location. No record for the exact diagnostic. |
| Credential value, provenance and validation | 74 | Resolves sources in order and validates the selected value. An explicitly empty environment or dotenv value stops the search and produces `secrets.key_missing`. | REQ-SAG-0401 for order and blank keyring values. HTTP-5 in `~/.config/atm/share/sc-ai/rulings-0300.md`, item 3, for the credential alphabet. No record for the empty environment or dotenv behavior. |
| Platform keyring adapter | 81 | Uses the credential variable as the service and the environment account, propagates cancellation and bounds the wait. | REQ-SAG-0401 for service and OS account; REQ-SAG-0103 for cancellation. No record for a bounded wait or the 15-second deadline. |
| Doctor base report | 83 | Reports resolved settings, consulted files, log root and key sources. The key section preserves use order and omits credential values. | ADR-SAG-0020, line 96, for settings. REQ-SAG-0503 for key order and sources. No record for the files and log-root report fields or exact field order. |
| Doctor model probing and diagnostics | 123 | Requests a keyed provider's model list and reports missing catalog models or providers that could not be checked. | REQ-SAG-0503 for checking model lists and warning about missing models. REQ-SAG-0812 for destination checks. No record for the `unchecked` report section. |
| Wire dispatch and lazy runtime | 60 | Selects the concrete decision and LLM adapters, opens the session store and defers provider, credential and project resolution until use. | ADR-SAG-0004, ADR-SAG-0023, REQ-SAG-0103, REQ-SAG-0021 |
| Decision run and logger lifecycle | 48 | Uses a supplied logger or opens a default logger. Closes an owned logger when run creation fails and retains the initial error. | ADR-SAG-0021. No record for the exact cleanup error context. |
| Session writer and reader entry points | 6 | Delegate to SQLite while keeping store construction behind the root for the Python binding. | ADR-SAG-0004, ADR-SAG-0023 |
| **Total** | **838** | | |

## Budget moves for Rand

| Move | Revision | sc-agent-config reduction | sc-agent-root increase |
| --- | --- | ---: | ---: |
| F12 and F13, run planning and doctor, from config to root | `ea54d259` | 488 | 517 |
| F10, credential lookup, from config to root | `fae0c77e` | 168 | 181 |

These are measured production-line deltas with the current `sc-lint` exclusions applied to both sides of each change. Item 6 of `~/.config/atm/share/sc-ai/rulings-0300.md` reserves cap changes for Rand.
