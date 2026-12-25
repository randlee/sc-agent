m-21: sc-agent-types behavior

Own typed contracts, canonical digest and shared parameterized retry behavior.

## Deliverables
1. Implement the owned behavior and its real deterministic tests.
2. Preserve the future integration criteria and remove the replaced implementation.

Future scope requiring its own plan review; no dispatch or implementation completion is claimed.

Architectural placement: sc-agent-types is tier 2, below all four service peers; it depends only on tier-1 schema.

Freeze Decision/Llm prepare/decode with typed DecisionReply and LlmReply preserving model_answered/usage. Support one private type per wire format, factory signature fn() -> Box<dyn Decision + Send + Sync> or fn() -> Box<dyn Llm + Send + Sync> where applicable. Move legacy schema() (979–1049) together with private answer_schema in the typed-contract change; include its remaining ask() caller in that behavior review so the call boundary is closed without exposing private helpers or adding a reverse dependency. Types keeps existing Error helpers, and freezes id/message access and additive context/attempt/session operations while retaining the lower failure. Store typed category, action and optional attempt/session fields. Keep internal ULID minting in types, Run exposure with its owner. Digest and request_digest belong here: use one stable canonical JSON encoding of the complete effective request and hash those exact bytes; question digest remains the canonical request restricted to one question. Use distinct question and request digest identities where both cross the schema boundary and the same provider/model identifiers wherever an existing API could mix them. Preserve key echo redaction through m-25. Own sole default retry data, classification and production fallback delay function. Typed classifier consumes supplied rules each attempt; include context-overflow classification from supplied response data where existing consumer behavior uses it. Validate max_sends > 0 and finite increasing factor > 1 once, clamp to duration bounds with bounded jitter only on fallback, honor exact Retry-After and shared deadlines per configured provider endpoint. Freeze approved class→id/category/action/attempts/deadline policy against the then-current REQ-SAG-0601 before dispatch. Non-retry status or final exhausted attempt returns typed category and final send count. Cancel observed before result wins. SendEffects callback takes shared &SendContext, no repeated timeout/cancel; HTTP consumes that exact contract. Reuse m-18’s sole Target::from_preflight carrier constructor: m-22 validates destination and configured provider/origin/plain-HTTP binding metadata together once before invoking the injected key lookup, which the constructor calls once. Do not add a second constructor or validator here. Keep the target opaque with no Debug; HTTP alone uses with_send_parts for the attached secret. m-25 alone edits the mixed Route body. Move legacy Cancel with the private helper/test already made deterministic in legacy by m-26. Do not expose private cancellation state to port it.

Prerequisite outputs: agt-m-14, agt-m-20. Each final public contract, caller fence and governing list is reviewed in this behavior wave.

The exact-five inherited-test redesign belongs to m-26, not this behavior bead. Preserve its controlled cancellation coverage when moving Cancel; no private state exposure or Clock trait.

Consume m-20’s typed reply value/model_answered/usage fields without dropping metadata; m1-15 and L2-27 remain FIX. Provider identity comes from the selected target, not a re-resolution. ADR-SAG-0023 governs what the storage handoff must retain.

Replace the temporary log-category SQLite lock-expiry action with its reviewed lock-specific action when this error-contract work lands; m-16 uses the unchanged error() mapping meanwhile (Q3-03 fix-smaller).

The session writer contract lives in sc-agent-types, consuming m-20 schema rows and the existing Error and Cancel:
```rust
pub trait SessionLog: Send + Sync {
    fn record_run(&self, run: &RunRow, cancel: &Cancel) -> Result<(), Error>;
    fn record_success(&self, query: SuccessfulQuery<'_>, cancel: &Cancel) -> Result<(), Error>;
    fn record_cached_entry(&self, entry: &RunEntryRow, cancel: &Cancel) -> Result<(), Error>;
    fn lookup_cached(&self, key: CacheKey<'_>, cancel: &Cancel) -> Result<Option<ResponseRow>, Error>;
    fn record_run_end(&self, end: &RunEndRow, cancel: &Cancel) -> Result<(), Error>;
}
```
record_success atomically records the message, successful response and run entry. record_cached_entry adds only a use of an existing response. lookup_cached uses request digest plus requested model and the greatest insert_seq. record_run records even an empty run. Callers supply entry_seq in input-submission order. The trait introduces no SQL engine, configuration lookup, clock or sleep. Controlled contract tests use the same typed rows and preserve original producing-tool identity on cache hits.

The separate reader contract is synchronous and read-only:
```rust
pub trait SessionLogReader: Send + Sync {
    fn query(&self, query: ReadQuery<'_>, cancel: &Cancel) -> Result<ReadRows, Error>;
}
```
Cache lookup stays on SessionLog; the reader has no cache or write operation. The root supplies each port separately; no concrete SQLite type crosses into core. record_run_end inserts only after successful command finalization, all submitted work drains, and the last run entry and tool result commits. An incomplete, cancelled or failed finalization writes no end; errors stay in the general log. This adds no old-version reader.

At first declaration, register only SessionLog and SessionLogReader in the existing trait guard alongside Decision/Llm; preserve all other package/data/error/boundary restrictions. Own scripts/gate/rewrite.py for this exact approved-port allowance. No new gate or trait family.

Controlled tests cover ULID and categories/retry-later classification, helpers, full request and question digest, five busy attempts, final timeout, 402 single attempt, bounded fallback, deterministic cancellation, canonical context/prompt cache separation and compare cargo tree against no-Tokio. Verify exact types/API compatibility outcomes in callers in this behavior wave. The named Cancel test is deterministic with controlled inputs, and the Cancel implementation moves here with its redesigned coverage. Verify the five SessionLog operations with controlled inputs and a contract implementation, including atomic-success semantics, cache-only entries and submission order. Controlled port tests cover success-only run completion and absence of an end after aborted finalization. Reader tests require expected versions, have no writer method, and leave cache lookup on the writer.

Future behavior plan, not in the move-only dispatch index. No group poured or QA pass claimed.

Metadata:
{
  "adrs": [
    "ADR-SAG-0001",
    "ADR-SAG-0004",
    "ADR-SAG-0023"
  ],
  "branch": "sprint/m-21-types-behavior",
  "closure_type": "boundary",
  "difficulty": "hard",
  "layer": 21,
  "model_class": "",
  "owned_paths": [
    "crates/sc-agent-types/",
    "crates/sc-agent/src/lib.rs",
    "crates/sc-agent/tests/",
    "crates/sc-agent-py/src/lib.rs",
    "crates/decidr/src/main.rs",
    "crates/decidr/tests/cli.rs",
    "crates/sitr/src/main.rs",
    "crates/sc-treesitter/src/lib.rs",
    "scripts/gate/rewrite.py",
    "boundaries/sc-agent-types/sc-agent-types.toml"
  ],
  "phase": "m",
  "pr_target": "sprint/m-20-schema-behavior",
  "relation": "must_follow",
  "release_train": "",
  "requirements": [
    "REQ-SAG-0002",
    "REQ-SAG-0010",
    "REQ-SAG-0016",
    "REQ-SAG-0017",
    "REQ-SAG-0601",
    "REQ-SAG-0901"
  ],
  "sprint": "m-21",
  "stack": "phase-m",
  "target_boundary": "sc-agent-types",
  "worktree": "../sc-agent-worktrees/sprint/m-21-types-behavior"
}