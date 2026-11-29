# m-18: http

## Description

Build one layer-3 blocking HTTP send_once; existing production callers remain unchanged.

### Deliverables
1. Put the shared Request/Reply/Failure/SendContext and credential/template values in sc-agent-types, used by both the sender and later shared retry code (ADR-SAG-0004, ANC-008/021/030).
2. Implement one no-redirect, whole-send-timeout sender with caller-preflight credentials, path refusal before worker start, attached-key redaction, typed timeout/cancellation/failure and status-preserving replies (REQ-SAG-0002, ANC-034).
3. Prove the boundary with controlled private worker/Agent seams and a tokio-free default dependency graph (ANC-017/0010).

### Does Not Close
m-22 owns URL/provider/origin/plain-HTTP validation before key resolution. m-21 owns shared retry/holdoff and uses this same SendContext. m-25 alone splits legacy Route::post and installs this sender with caller preflight/adapters; this bead claims no production integration.

## Acceptance criteria

boundary:sc-agent-http — No-network in-crate tests inspect the private Agent builder's config: supplied timeout equals timeouts().global, max_redirects is0, and statuses are not converted to transport errors. A private wait function consumes a controlled poll/channel result plus scripted cancellation; tests drive ready/cancel/abandon outcomes without a real sender or scheduling race. A private worker-start seam proves malformed/absolute/authority-overriding paths never start a worker. Inject timeout and other transport failures to assert distinct Failure variants with the baseline IDs/category/actions; controlled replies include401/429 unchanged. Capture an adapter auth template/key to verify attachment, and echo the attached key in body/headers/error to verify redaction without dropping other text. A failed injected lookup returns its original error before any worker starts. No elapsed-time timeout or provider-success claim, sleep or public testing seam.

Run crate tests, cargo fmt/clippy, workspace build and boundary/architecture guards. `cargo tree -p sc-agent-http -e normal,build` with default features lists no tokio. No production cutover is claimed. At sprint end, report the per-crate count and overage; list unresolved overage at wave/phase close. It never blocks this sprint.
