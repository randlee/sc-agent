# SUPERSEDES (loop round 1 restart, ANC-006 planning)

Fresh history `phase-m/ANC-006/planning/loop-r1-restart-r1` supersedes the in-use history
(docs/plans/phase-m/anchor-runs/tune-ANC-006-planning-2) and trial-2 copies.

Why: the anchor and test set changed.
- Lock-time fixture fix (not the round's one change): pass fixture widened to the whole statement
  ("...never changes it: it does not alter its level, sinks or flush policy, wrap it, or close it.").
  pass_covers yes 0.86/0.91, fail_breaks yes 1.0/1.0 (lock1.json, lock2.json). Anchor copy v3.
- `topical` (documentation only) labelled relevant=no / not_applicable before any answer in this
  history: it plans no code that receives, wraps, flushes or closes an injected logger (scope).
  Prior evidence: trial 2 relabel. In-scope silent case `silent` retained.
Statement and scope unchanged. Oracle frozen before any Jev answer (oracle.sha256, oracle.frozen-at.txt).

## r2 (fresh history `phase-m/ANC-006/planning/loop-r1-restart-r2`, supersedes restart-r1)
Anchor changed (copy v4): scope -> "adds or changes how sc-agent handles an injected sc-observability
Logger: receiving it, writing to it, or changing its level, sinks, wrapping, flushing or closing".
Located cause (t1 6/9; diag1 extra questions s1-s3, why_rel): the old scope did not name the forbidden
act (changing an injected logger), so compliant/fixture_pass/boundary/exception items read "plans no
work the scope names" (no 0.76-0.89 on fixture-pass, boundary, exception). The "if it said X" s2 wording
gave every case its expected verdict at 0.6 on both repeats. Test cases unchanged (oracle-r2.json is
byte-identical to oracle.json). Drift note: "writing to it" is sc-agent handling an injected logger, the
subject of the statement; not wider than the statement.
