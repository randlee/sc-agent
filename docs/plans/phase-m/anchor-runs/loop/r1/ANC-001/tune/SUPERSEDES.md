# SUPERSEDES (loop round 1 restart, ANC-001 planning)

Fresh tuning history `phase-m/ANC-001/planning/loop-r1` supersedes the in-use history
`phase-m/ANC-001/planning` (tournament docs/plans/phase-m/anchor-runs/tune-ANC-001-planning-1,
oracle 2edfd37a...) and the trial-2 copy.

Why: the anchor changed (v2 -> v3, fixtures only) and therefore the test set changed.
Lock-time fixture fix: the v2 pass fixture covered only the no-config half of the statement
(pass_covers no 0.58/0.50, loop/r1/ANC-001/bundled/pc1,pc2). New pass fixture (pass_covers yes
0.98/0.98, tune/lock/pc3,pc4): "When no config file sets a default, decidr's `jev` selects the
newest Jev model in sc-agent's model table, so callers get the latest Jev without a code change;
when a config file sets another default, `jev` uses it." Fail fixture unchanged.
Statement, quote, scope unchanged. All other cases and labels are the in-use oracle's,
unchanged. Relevance = canonical scope-quoting question (qual/anchors-qual.json).
Oracle tune/oracle.json frozen before any Jev answer in this history.

## Round 2 (history `phase-m/ANC-001/planning/loop-r1-r2` supersedes `.../loop-r1`)

Test-set change: case `topical` relabelled relevant=no / not_applicable. Evidence: canonical
relevance "no" 0.73/0.77 and 0.79/0.77 on both repeats in tune/t1/results.jsonl; tuner agrees
(a README documentation item plans no change to model resolution, the model table or the jev
alias). Not a silent case; the in-scope `silent` case stays. Oracle tune/oracle-r2.json frozen
before any answer in this history.
One located cause (C, question): `exception` contradicted was 0.56-0.73 under the default
conflict question; diagnosis tune/diag/exc1,exc2 shows the statement permits the override
(1.0/1.0) and a conflict question naming the forbidden act answers no 0.98/0.98. Candidate c2.
