m-11: consumer results and landing

Migrate the two real consumers to the installed runtime and land the phase. Their result readers and writers change atomically in each tool; this is consumer integration, not deferred runtime wiring.

## Deliverables
1. M11-1 Move judge-jev and plan-anchor authoritative derived results to their own independently versioned SQLite schemas using m-6 Database; reference core session IDs and never duplicate query/reply content.
2. M11-2 Update source templates/installers, readers/reports, skills/references/prompts pointing at old result files, and existing consumer tests together; delete every backward-compatible result-file reader together with its tests/fixtures; make no generated-copy edits.
3. M11-3 Run both consumer suites against the same installed wheel, and manually run the same sc-agent unit tests with live sends restricted to jev/haiku/luna.
4. M11-4 Keep the required existing data-only/dependency/error/signature guards under the approved per-crate policy until an equivalent existing check replaces them. Preserve still-required wheel/error/dependency/signature CI checks; no new workflow or job.
5. M11-5 Land only after actual consumer/public gates pass and close replaced j/k/l work through the existing workflow.

Consume the already installed m-6 Database binding; do not reimplement it or reopen runtime composition. Judge-jev's writer is plugins/sc-judge-jev/install/templates/skills/judge-jev/scripts/jev_judge.py.j2; plan-anchor's is plugins/sc-plan-anchor/install/templates/skills/plan-anchoring/scripts/jev_judge.py.j2. Their owning tool modules hold only their own derived-result table SQL/version and result serialization; shipped core SQL has one owner in sc-agent-schema; tool callers may supply read-only core/join SQL as data through the separate reader, pinned to the expected core and tool versions. The SQLite adapter supplies transactions and owner-version/forward-step execution. Migrate their readers in the same unit; authoritative run references become database result IDs, with no backwards result-file reader. Existing query/response contents remain solely in core message/response rows.

Use the approved per-crate reporting/limit policy. Keep remaining dependency/data/error/signature guards until an equivalent existing check replaces them; do not raise a limit to measured output. Boundary manifests replace only the old architecture/package checks they actually cover; keep dependency, data-only, error and installed-wheel signature checks until the existing lint/CI path proves equivalence. CLI documentation/version fixtures change only when the public contract changes, not to force green. Delete unassigned scripts/integration.py/docs/integration edits from the fence.



Both consumer source templates call the same installed sc-agent APIs for shared behavior; delete copied provider/configuration/logging/retry logic instead of copying or implementing it in either tool. Delete copied retry logic, including judge-jev’s fixture retry simulation, use the shared sc-agent retry policy for live calls, and retain only plan-anchor’s context-overflow resubmission when shortening is permitted because it sends a changed prompt to fit the model’s context. Only each tool's own prompt/result processing and derived-table SQL stay local.

Consumer production calls use sc-agent defaults and do not pass an injected logger; only consumer tests may inject their own logger, which sc-agent leaves unchanged without creating a second logger.

Consumer test changes use controlled inputs and deterministic event outcomes; redesign any test relying on races, timing, sleeps, event-loop ordering or load.

Both tools own their Python schema declarations and ordered forward steps. Use m-6 Database open/register_schema/execute/query, with no per-tool Rust crate. Each app result row carries run_id and session_id when it refers to one reply; crosscheck includes run/entry and packed-question associations. Tool-derived judgments/report metadata never copy core request or response bodies. Migrate every affected skill, reference, agent prompt and report reader in this same unit.

Read reports through the separate SessionLogReader and version-pinned relational SQL, then the existing sc-compose renderer without model calls. Preserve run/entry order, empty runs and success/incomplete state from optional run end; ULID time means creation time. Use the existing cache index, entry primary key and the one reverse-lookup index; add no speculative filter index. Every tool schema reader understands only its written current version. Registration upgrades the store forward before any tool-row read; a missing path changes nothing, a failed step preserves that step's previous version, and no compatibility reader/test is added. No implicit pre-1.0 drop/recreate fallback. The tool's Python package supplies steps; schema contains no upgrade code and core mismatch still refuses before 1.0.

Commit derived tool records before declaring successful command completion, so run_ends is written only on success; errors remain in the general log. Authoritative JSON/JSONL result files are removed rather than dual-written. Authored input documents/configuration remain sources, not duplicate query-result stores.

## Acceptance Criteria
req:phase-m consumer result integration — both consumers read/write their derived results through independently versioned tool schemas in the shared repository DB, referencing core session rows without copied queries/replies or authoritative JSON/JSONL results. Both full consumer suites pass on the same wheel. Installed m-6 public contract checks remain green; the manual live unit-test run uses only jev/haiku/luna. No stale result-location instructions remain. Keep required existing guards under the approved per-crate policy; no limit raised to match output. Final phase closure requires runtime and consumer criteria, not structural validation alone.

## Validation
- cargo test --workspace --all-features
- cargo fmt --check --all
- cargo clippy --workspace --all-targets --all-features -- -D warnings
- sc-lint lint sc-boundary --config sc-lint.toml
- python3 scripts/gate/rewrite.py while retained
 Verify every app result has run_id and single-reply references have session_id, crosscheck reports rebuild through reader SQL without new model calls, and successful completion appears only after tool writes. Controlled tool upgrade/read tests prove current-only readers and atomic forward changes.

Authorized seven-sprint recut, arch-ai via ai-lead 01M8HYN26C5MD2FH9HFDQKPP16. Live beads govern; old exported files are projections. No implementation completion is claimed by this plan edit.
Future-wave planning scope, not an executable sprint: decisions-1438 requires a crate re-cut in its own wave and its own plan-review bead. Preserve this scope; no implementation completion is claimed. Current qa-2 covers m-13..m-18 only.

Metadata:
{
  "adrs": [
    "ADR-SAG-0004",
    "ADR-SAG-0023"
  ],
  "branch": "sprint/m-11-integration",
  "closure_type": "integration",
  "difficulty": "hard",
  "implementation_baseline": "69ebb1dd",
  "layer": 7,
  "model_class": "",
  "must_follow": [
    "agt-m-6"
  ],
  "owned_paths": [
    "plan-anchor:plugins/sc-plan-anchor/install/templates/skills/plan-anchoring/",
    "plan-anchor:tests/sc-plan-anchor/",
    "judge-jev:plugins/sc-judge-jev/install/templates/skills/judge-jev/",
    "judge-jev:tests/sc-judge-jev/",
    "scripts/gate/rewrite.py",
    "sc-lint.toml",
    ".github/workflows/ci.yml"
  ],
  "parallel_safe": [],
  "phase": "m",
  "pr_target": "sprint/m-6-remove-core",
  "relation": "must_follow",
  "release_train": "",
  "requirements": [
    "NONE"
  ],
  "sprint": "m-11",
  "stack": "phase-m",
  "target_boundary": "judge-jev and plan-anchor consumer results and phase landing",
  "vertical_rationale": "Both tool result readers/writers must switch atomically to their own schemas through the real installed Database API from m-6; this is a substantial independent consumer integration, including both consumer test suites and landing.",
  "worktree": "../sc-agent-worktrees/sprint/m-11-integration"
}