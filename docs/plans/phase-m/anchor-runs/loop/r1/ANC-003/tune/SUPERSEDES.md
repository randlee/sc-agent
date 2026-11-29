# SUPERSEDES (loop round 1 restart, ANC-003 planning)

Fresh history `phase-m/ANC-003/planning/loop-r1-restart-r1` supersedes the in-use history
(tune-ANC-003-planning-1), trial-2 and trial-3 copies.
Why: anchor changed (lock-time fixture fix on the copy, v4). Old pass fixture "The v1 run-record reader is
deleted together with its tests and fixtures." read pass_covers no 0.33/0.25; "When the v1 ... removed,
its code and its tests are both deleted." no 0.19/0.28; why_miss: only the reason clause missing (yes 0.96/0.97).
New pass fixture: "The backward-compatible v1 run-record reader is removed by deleting both its code and its
tests; backward-compatible reads are baselined later in SQLite." pass_covers yes 0.86/0.86, fail_breaks yes
0.97/0.94 (lock*.json, lockb*.json). It restates the statement's own reason; no requirement added.
Test cases: the trial-3 oracle with only the fixture-pass text replaced. Frozen before any answer.
Statement and scope unchanged.
