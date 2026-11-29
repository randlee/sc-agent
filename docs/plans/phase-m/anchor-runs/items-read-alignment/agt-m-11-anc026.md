# m-11: consumer results and landing

## Description

Migrate the two real consumers to the installed runtime and land the phase. Their result readers and writers change atomically in each tool; this is consumer integration, not deferred runtime wiring.

### Deliverables
1. M11-1 Move judge-jev and plan-anchor authoritative derived results to their own independently versioned SQLite schemas using m-6 Database; reference core session IDs and never duplicate query/reply content. Core table definitions stay in sc-agent-schema: this sprint adds no CREATE TABLE, ALTER TABLE or CREATE INDEX for a core table. Its report queries are read-only SELECT statements passed as data.
2. M11-2 Update source templates/installers, readers/reports, skills/references/prompts pointing at old result files, and existing consumer tests together; delete every backward-compatible result-file reader together with its tests/fixtures; make no generated-copy edits.
3. M11-3 Run both consumer suites against the same installed wheel, and manually run the same sc-agent unit tests with live sends restricted to jev/haiku/luna.
4. M11-4 Keep the required existing data-only/dependency/error/signature guards under the approved per-crate policy until an equivalent existing check replaces them. Preserve still-required wheel/error/dependency/signature CI checks; no new workflow or job.
5. M11-5 Land only after actual consumer/public gates pass and close replaced j/k/l work through the existing workflow.

## Acceptance criteria

### Acceptance Criteria
req:phase-m consumer result integration — both consumers read/write their derived results through independently versioned tool schemas in the shared repository DB, referencing core session rows without copied queries/replies or authoritative JSON/JSONL results. Both full consumer suites pass on the same wheel. Installed m-6 public contract checks remain green; the manual live unit-test run uses only jev/haiku/luna. No stale result-location instructions remain. Keep required existing guards under the approved per-crate policy; no limit raised to match output. Final phase closure requires runtime and consumer criteria, not structural validation alone.

### Validation
- cargo test --workspace --all-features
- cargo fmt --check --all
- cargo clippy --workspace --all-targets --all-features -- -D warnings
- sc-lint lint sc-boundary --config sc-lint.toml
- python3 scripts/gate/rewrite.py while retained
 Verify every app result has run_id and single-reply references have session_id, crosscheck reports rebuild through reader SQL without new model calls, and successful completion appears only after tool writes. Controlled tool upgrade/read tests prove current-only readers and atomic forward changes.
