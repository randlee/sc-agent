# sc-agent-root size justification

Rand's limit is 760 production lines. The F10 move brought the crate from 691 to 872. This review brings it to 860 as measured by `sc-lint lint line-counts`, leaving 100 lines over the limit. The file counts are `constants.rs` 22, `doctor.rs` 225, `lib.rs` 128, `planning.rs` 280, and `secrets.rs` 205. Rand uses this note to review the remaining excess. Delete it when the crate fits the approved limit.

## Ordered review

1. **First check.** F10, F12 and F13 place credential lookup, run planning and doctor in this crate (Rand, 2026-12-02 at 02:15, `/Users/randlee/github/sc-agent/.sc/size-ledger/review-97209e94/CLEANUP.md`). Moving those features back would reverse that decision. Runtime assembly keeps the SQLite and logger dependencies behind the composition root (ADR-SAG-0004, ADR-SAG-0021, ADR-SAG-0023).
2. **Duplication.** Run and doctor now share the endpoint preflight call. The value and source APIs share one credential validation path, and the OS account and credential lookups share one injected environment search. The planner reads the model from settings, finds the latest release without sorting or copying its date, and borrows selected rows. Doctor keeps distinct key provenance and model warnings paths because they produce different report sections and handle failures differently (REQ-SAG-0401, REQ-SAG-0503).
3. **Dependency-provided work.** The root calls the HTTP sender directly. Config supplies layered settings and provenance (ADR-SAG-0020), wire crates construct requests, and shared types enforce the credential destination before lookup (REQ-SAG-0812). Dotenvy supplies parsing, while the root selects the repository file, reads under the injected lookup order and redacts parse errors (REQ-SAG-0401). Keyring supplies the OS operation, and the shared cancellation primitive supplies the wait. The root still has to schedule the platform read and map its outcomes (REQ-SAG-0103, REQ-SAG-0401).
4. **Dead code.** Removed the private HTTP forwarding wrapper, the separate OS keyring forwarding helper and the duplicate selected-model storage. Every remaining production helper participates in run assembly, doctor or credential lookup. The workspace has no external callers of the Rust `Probe` and `model_ids` exports. Their public declarations stay under this task's behavior-preservation constraint. There is no record requiring those exact Rust names.

## Retained code

| Candidate | Why it stays | Source |
| --- | --- | --- |
| Run settings, options and early validation | Applies caller overrides and retains the configuration and candidate rows before project or credential resolution. | ADR-SAG-0020, REQ-SAG-0021, REQ-SAG-0103 |
| Candidate ordering and fallback | Preserves newest-release ties, keyless preference, precedence between endpoint and key checks, and error context between keyed providers. | REQ-SAG-0102, REQ-SAG-0103, REQ-SAG-0812, REQ-SAG-0815. No record for the exact nested error context. |
| Timeout, system prompt and retry selection | Chooses the configured timeout, resolves the requested or seeded prompt, and layers retry overrides. | REQ-SAG-0017 for retryable failures. No record for every fallback or literal default. |
| Dotenv path and error adaptation | Parses the repository-root file and reports parse location without exposing the offending contents. | REQ-SAG-0401. No record for the exact error wording. |
| Credential value, provenance and validation | Resolves from the documented sources in order and shares rejection of empty or malformed values between the run and doctor paths. | REQ-SAG-0401. No record for the exact ASCII predicate. |
| Platform keyring adapter | Uses the credential variable as the service and the environment account, bounds the blocking read and propagates cancellation. | REQ-SAG-0401, REQ-SAG-0103. No record for the exact timeout duration. |
| Doctor base report | Reports resolved settings, consulted files, log root and key sources. The key section preserves the model-candidate order and omits credential values. | ADR-SAG-0020, REQ-SAG-0401, ADR-SAG-0021. No record for the exact section field order. |
| Doctor model probing and diagnostics | Builds each keyed provider's wire request, decodes model IDs and reports unconfigured models or providers that could not be checked. | REQ-SAG-0503, REQ-SAG-0812. No record for the public Rust probe helpers. |
| Wire dispatch and lazy runtime | Selects the concrete decision and LLM adapters, opens the session store and defers provider, credential and project resolution until use. | ADR-SAG-0004, ADR-SAG-0023, REQ-SAG-0103, REQ-SAG-0021 |
| Decision run and logger lifecycle | Uses a supplied logger or opens a default logger. Closes an owned logger when run creation fails and retains the initial error. | ADR-SAG-0021. No record for the exact cleanup error context. |
| Session writer and reader entry points | Delegate to SQLite while keeping store construction behind the root for the Python binding. | ADR-SAG-0004, ADR-SAG-0023 |
