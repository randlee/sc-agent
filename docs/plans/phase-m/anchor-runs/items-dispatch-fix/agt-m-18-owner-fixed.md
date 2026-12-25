m-18: http

Build one layer-3 blocking HTTP send_once; existing production callers remain unchanged.

## Deliverables
1. Put the shared Request/Reply/Failure/SendContext and credential/template values in sc-agent-types, used by both the sender and later shared retry code (ADR-SAG-0004, ANC-008/021/030).
2. Implement one no-redirect, whole-send-timeout sender with caller-preflight credentials, path refusal before worker start, attached-key redaction, typed timeout/cancellation/failure and status-preserving replies (REQ-SAG-0002, ANC-034).
3. Prove the boundary with controlled private worker/Agent seams and a tokio-free default dependency graph (ANC-017, REQ-SAG-0009/0010).

## Does Not Close
m-22 owns URL/provider/origin/plain-HTTP validation before key resolution. m-21 owns shared retry/holdoff and uses this same SendContext. m-25 alone splits legacy Route::post and installs this sender with caller preflight/adapters; this bead claims no production integration.

sc-agent-http is the layer-3 core-service HTTP implementation shared by decision and LLM callers. Shared client-free value contracts live once in layer-2 sc-agent-types; m-18 owns only additive declarations in its src/lib.rs after m-14. This narrow cross-crate contract precedes both sender and retry consumers; m-15/m-16 do not edit that file. No dependency on legacy sc-agent, Cancel or m-21, no new trait or second SendContext.

Public signature contract (Value is serde_json::Value; all strings owned unless noted):
```rust
// sc-agent-types, tier 2: all shared value types in this block.
SendContext<'a> { cancelled: &'a dyn Fn() -> bool, timeout: Duration }
AuthTemplate { header_name: String, value_prefix: String }
Target { /* private endpoint: String, key: Option<String> */ }
// sc-agent-types, tier 2: bodies of both Target methods below.
Target::from_preflight(endpoint: String,
    lookup_key: impl FnOnce() -> Result<Option<String>, Error>) -> Result<Target, Error>
Target::with_send_parts<T, E>(&self,
    send: impl FnOnce(&str, Option<&str>) -> Result<T, E>) -> Result<T, E>
Request { target: Target, path: String, headers: Vec<(String, String)>,
    body: Value, auth: Option<AuthTemplate> }
Reply { status: u16, headers: Vec<(String, String)>, body: String }
Failure { Timeout(Error), Other(Error) }
// sc-agent-http, tier 3: send_once body, private Agent/worker-start/wait
// helpers and their in-crate test helpers and tests.
sc_agent_http::send_once(request: Request, ctx: &SendContext<'_>) -> Result<Reply, Failure>
```
Target has no Debug/serialization. from_preflight invokes the caller's fallible key lookup exactly once, retaining its original error; with_send_parts lends endpoint/key to the HTTP sender's real fallible operation, not a public key getter. These functions do not certify provider policy: m-22 checks URL/provider/bound origin/plain HTTP before calling the constructor, and the transport trusts that caller precondition. No duplicate preflight validator or key lookup is added to the sender. AuthTemplate comes from the adapter; the sender attaches header_name with value_prefix plus the attached key (omits it for a keyless target).

Before spawning a worker, reject malformed, absolute/scheme-bearing or authority-overriding paths (including //); joining the origin-relative adapter path cannot replace the checked endpoint's authority. A refused path starts no worker. Use one private Agent builder with max_redirects(0), http_status_as_error(false) and timeout_global(Some(ctx.timeout)); it covers the whole send/body read. Move owned request/key/body into the blocking worker. Check cancellation before dispatch and before accepting a ready result; observed cancellation returns without claiming that the abandoned worker stopped. No retry loop, provider/status table, config/keyring lookup or redirects.

Every received status, including401/429, returns Reply for m-21 classification. Timeout -> Failure::Timeout(error("http.network", detail)); other transport/path failures -> Other(error("http.network", detail)), category network/action 'Retry later.'. Cancellation -> Other(error("decision.cancelled", "request cancelled")), category cancelled/action 'Fix the named input or provider response.'. Preserve baseline IDs and full lower text except attached-key redaction in body, headers and errors before return/classification/logging. Credential/plain-HTTP refusals remain m-22 preflight errors, not a competing sender mapping (REQ-SAG-0002/0016/0017).

Use existing ureq/json and serde_json; keep ureq transport types private. Public JSON body/values use serde_json::Value. m-18 follows m-14. m-19 owns shared workspace Cargo.toml/Cargo.lock, boundaries and publish closure. Before guard runs, the execution stack includes the approved gate-policy changes; this bead edits no gates. Per-crate limit:200, source docs/plans/phase-m/anchor-tuning/per-crate-size-table.txt.

Own crates/sc-agent-http/Cargo.toml for this crate’s dependencies. HTTP uses existing ureq/json, serde_json and its types edge. Reuse existing manifest versions/features and locked resolutions. m-19 made the first registration of the six layer-1 crate manifests (third-party deps, publish metadata) at 9245ac11; from then on each crate's sprint owns its own Cargo.toml.

These are architectural tiers from ADR-SAG-0004; metadata.layer is stack position. This new single-send boundary delegates network I/O to the existing ureq library and copies no legacy Route helper, parser, provider/key policy or retry loop. The existing Route::post remains a higher-level production caller; m-25 owns its later sender handoff and removal of the legacy network block. Verify the new implementation contains no copied custom Route block; this does not claim that the production handoff has occurred.

boundary:sc-agent-http — No-network in-crate tests inspect the private Agent builder's config: supplied timeout equals timeouts().global, max_redirects is0, and statuses are not converted to transport errors. A private wait function consumes a controlled poll/channel result plus scripted cancellation; tests drive ready/cancel/abandon outcomes without a real sender or scheduling race. A private worker-start seam proves malformed/absolute/authority-overriding paths never start a worker. Inject timeout and other transport failures to assert distinct Failure variants with the baseline IDs/category/actions; controlled replies include401/429 unchanged. Capture an adapter auth template/key to verify attachment, and echo the attached key in body/headers/error to verify redaction without dropping other text. A failed injected lookup returns its original error before any worker starts. No elapsed-time timeout or provider-success claim, sleep or public testing seam.

Run crate tests, cargo fmt/clippy, workspace build and boundary/architecture guards. `cargo tree -p sc-agent-http -e normal,build` with default features lists no tokio. No production cutover is claimed. At sprint end, report the per-crate count and overage; list unresolved overage at wave/phase close. It never blocks this sprint.



Metadata:
{
  "adrs": [
    "ADR-SAG-0004"
  ],
  "branch": "sprint/m-18-http",
  "closure_type": "boundary",
  "difficulty": "hard",
  "layer": 7,
  "model_class": "",
  "owned_paths": [
    "crates/sc-agent-http/",
    "crates/sc-agent-types/src/lib.rs"
  ],
  "phase": "m",
  "pr_target": "sprint/m-14-types",
  "relation": "must_follow",
  "release_train": "",
  "requirements": [
    "REQ-SAG-0002",
    "REQ-SAG-0009",
    "REQ-SAG-0010",
    "REQ-SAG-0016",
    "REQ-SAG-0017"
  ],
  "sprint": "m-18",
  "stack": "phase-m",
  "target_boundary": "sc-agent-http",
  "vertical_rationale": "Shared client-free transport values must exist in sc-agent-types before the HTTP sender and later retry loop can use the same definitions; m-18 adds only those declarations plus the one sender, after m-14, without colliding with m-15/config or m-16/sqlite.",
  "worktree": "../sc-agent-worktrees/sprint/m-18-http"
}