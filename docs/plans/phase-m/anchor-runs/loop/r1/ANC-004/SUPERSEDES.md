# SUPERSEDES (loop round 1, ANC-004 planning)

Fresh tuning history `phase-m/ANC-004/planning/loop-r1` supersedes the in-use history
`phase-m/ANC-004/planning` (tournament docs/plans/phase-m/anchor-runs/tune-ANC-004-planning-2,
oracle 7ffe4db1...) and the trial-3 copy history `phase-m/ANC-004/planning/trial3`.

Why: the test set changed. Case `topical` ("Document how large a request can be in the decidr
README.") is labelled relevant=no / not_applicable. Evidence (recorded in trial 3,
docs/plans/phase-m/anchor-runs/trial3/ANC-004/r1/results.jsonl): the canonical relevance
question answered "no" at 0.85/0.86 on both repeats, and this tuner agrees: a documentation-only
item plans no request size check, record size check or size-error handling. An in-scope silent
case (`silent`, size error mapping) remains. The relevance question becomes the canonical
scope-quoting wording; addressed and contradicted are unchanged from the in-use set.

Anchor statement, scope, fixtures: unchanged (ANC-004 v2). Oracle file = trial-3 oracle-v2.json
(sha256 2d960a94...), frozen here before any Jev answer in this history.
