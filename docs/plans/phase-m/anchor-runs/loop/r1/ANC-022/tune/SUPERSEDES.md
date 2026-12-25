# SUPERSEDES

loop r1 restart of ANC-022: fresh history `phase-m/ANC-022/planning/loop-r1`, correlation `phase-m-loop-r1-tune-ANC-022-planning-3`, oracle `oracle.json` (sha256 in `oracle.sha256`), tournament `t1`.
Supersedes tune-ANC-022-planning-1 and -2 and the in-use sealed set on agt-czru.1 (digest 1dcf91c9...), all tuned for the previous statement
"sc-agent has no hard-coded row for a local model: a local model's URL and model id come only from config."
Why: the statement changed to the 09:16 approved text (Rand 08:22 quote); Rand 08:13 "1 - a" = fresh history. Old exclusions and overrides do not carry over.
Earlier history and loop/r1/ANC-022/bundled/ stay as evidence, unchanged.

## Round 1 change (tournament t2) supersedes r0 (t1)
Fresh history again: correlation `phase-m-loop-r1-tune-ANC-022-planning-4`, oracle `oracle.json` (sha in `oracle.sha256`); r0 inputs kept in `r0/`, results in `t1/`.
Changed: (located cause, relevance) scope gains "; moving that code unchanged is not adding or changing it" (diag rel_move: exception no 0.94/0.96 vs 0.20/0.20);
lock-time fixture fix: fail fixture 2 reworded as planned work (it read as a state; t1 relevance no 0.80-0.86 = false stop; diag ff2alt relevance yes 0.94/0.96);
test set: `silent` relabelled not_applicable (relevance no >=0.6 both repeats, tuner agrees; evidence in oracle rationale) and replaced by in-scope silent case `silent-2`.
