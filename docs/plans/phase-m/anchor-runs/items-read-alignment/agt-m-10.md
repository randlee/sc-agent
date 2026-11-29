m-10: `sc-llm` (new code)

Implement the non-streaming LLM caller and history orchestration in sc-llm against m-21's injected send/history/record contracts. Plain JSON-in/JSON-out library calls are usable without SQLite.

## Deliverables
1. M10-1 Implement LlmRun construction, call/close via the shared OpenAI/Anthropic factories, preflight, sender/resend and grouped private effects.
2. M10-2 Implement current-schema history reconstruction and resume orchestration against the supplied history/recording callbacks. No streaming, tools or failover.

## This Sprint Does Not Close
Persisted public resume/session results and actual configured policy/credentials through the CLI/wheel close in m-6, using real m-16/m-24 Db. Controlled history doubles here are boundary proof, not live persistence evidence.

Use the m-21 Llm trait for JSON-in/JSON-out calls, with one OpenAI-compatible and one Anthropic-compatible implementation shared by every provider speaking that format; LlmRun consumes those contracts and the two injected session ports. No decision-runner peer dependency, second logger, private sender or shape-specific retry. Existing shared setup and Select/SendContext values own precedence and cancellation. Controlled library tests inject the session ports; they make no claim of production SQLite persistence.

sc-llm implements --resume: resuming a decision session continues it as an LLM session. Load its original request and normalized prior result, use the stored full canonical conversation, append the new user message and call the same Llm path. A decision result becomes the prior assistant message; new replies get a new Rust SessionId and store their complete conversation without a parent_session_id column, with no changes to old rows. Missing/unsupported history errors make no send. Recording callback errors preserve original provider error context. The SQLite backend and public dispatch are supplied by m-6, not implemented as a fake backend here.

Script send/wait/now/delay and history inputs deterministically, including decision-to-LLM conversion, multi-hop history, cancellation, failed recording and missing history. Preserve the same abandoned blocking-send disposition. Only crates/sc-llm/ may change: dependencies and shared entrypoint registration were fixed by m-21. No production timing/sleep/order assumptions in tests.

All changes land in sc-llm, architectural tier 5: it combines lower shared config/log/sender and pure wire-format contracts into LLM call/history operations; those caller-specific operations do not belong in a shared lower crate.

History callbacks read only the current record schema they write; before SQLite schema 1.0, no older-version reader or fallback is used.

Pass the resolved caller waits, limits and busy/quota rules to shared retry/holdoff; this caller reuses that algorithm and adds no provider-name, host or status-code table to it.

Use the injected SessionLogReader for current-version session/history lookup and SessionLog for writes/cache. The SQLite driven implementations belong to m-24; roots in m-6/m-24 inject them, never a concrete adapter into sc-llm. Fixed core read SQL comes from schema; caller read SQL is version-pinned data. Missing/unsupported history still sends nothing. Successful command finalization follows the shared run-end contract after its entries commit; no private completion table or copied reader. Core call semantics stay above the shared contracts, in tier5.

## Acceptance Criteria
boundary:sc-llm — real library calls through both Llm formats return normalized JSON under controlled effects without a decision request. Controlled current-schema history proves original request/answer inclusion, full-conversation new LLM response, immutable old history, missing/schema error before send and original error preservation on recording failure. No stub branch, fake persisted session, HTTP-in-shape or peer dependency. Target crate tests/lints, workspace build and boundary lint pass.

## Validation
- cargo test --workspace --all-features
- cargo fmt --check --all
- cargo clippy --workspace --all-targets --all-features -- -D warnings
- sc-lint lint sc-boundary --config sc-lint.toml
- python3 scripts/gate/rewrite.py while retained


Authorized seven-sprint recut, arch-ai via ai-lead 01M8HYN26C5MD2FH9HFDQKPP16. Live beads govern; old exported files are projections. No implementation completion is claimed by this plan edit.
Future-wave planning scope, not an executable sprint: decisions-1438 requires a crate re-cut in its own wave and its own plan-review bead. Preserve this scope; no implementation completion is claimed. Current qa-2 covers m-13..m-18 only.

Metadata:
{
  "adrs": [
    "ADR-SAG-0004",
    "ADR-SAG-0023"
  ],
  "branch": "sprint/m-10-llm",
  "closure_type": "boundary",
  "difficulty": "hard",
  "implementation_baseline": "69ebb1dd",
  "layer": 5,
  "model_class": "",
  "must_follow": [
    "agt-m-21",
    "agt-m-22",
    "agt-m-18"
  ],
  "owned_paths": [
    "crates/sc-llm/"
  ],
  "parallel_safe": [],
  "phase": "m",
  "pr_target": "sprint/m-22-config-behavior",
  "relation": "parallel_safe",
  "release_train": "",
  "requirements": [
    "REQ-SAG-0001",
    "REQ-SAG-0002",
    "REQ-SAG-0007",
    "REQ-SAG-0008",
    "REQ-SAG-0010",
    "REQ-SAG-0016",
    "REQ-SAG-0017",
    "REQ-SAG-0601"
  ],
  "sprint": "m-10",
  "stack": "phase-m",
  "target_boundary": "sc-llm",
  "vertical_rationale": "",
  "worktree": "../sc-agent-worktrees/sprint/m-10-llm"
}