# Phase M clause review

## m-6 · ANC-002

> Until SQLite schema 1.0, sc-agent, judge-jev and plan-anchor must read only the record schema version they write and contain no reader for an older version, so read and write stay in step.

**Clause**

> Non-resume session readers accept only the current schema written by the session writer.

The existing paragraph already removes backward-compatible readers and the next sentence covers resume. This clause makes the acceptance rule explicit for the other composed readers.

## m-8 · ANC-026

> Every core table's SQL is defined in `sc-agent-schema` and nowhere else.

**Clause**

> sc-agent-sqlite executes supplied SQL and defines no SQL.

The boundary owns execution, including transactional upgrades, under the frozen SQL ownership in sc-agent-schema.

## m-11 · ANC-030

> Retry and holdoff code must take its waits, limits and busy and quota rules as parameters from the calling layer and contain no provider name, host or status-code table.

**Clause**

> Delete copied retry logic, including judge-jev’s fixture retry simulation, use the shared sc-agent retry policy for live calls, and retain only plan-anchor’s context-overflow resubmission when shortening is permitted because it sends a changed prompt to fit the model’s context.

The owner’s fixture ruling allows one answer or one error per answers-file entry and requires rejecting attempts lists. Judge-jev’s source template still contains the obsolete fixture loop in `run_batch_job` (lines 874–902). Plan-anchor’s `judge_with_policy` (lines 1778–1822) resubmits only after `halve_item` changes the prompt, and its unshortened full-item path still returns `PLAN.TOO_LARGE` on context overflow.
