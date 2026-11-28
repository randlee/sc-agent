ai-lead independent check of wave-2 repair (worktree records/cleanup-wave2, uncommitted, base 573fd4cb), against wave2-render-proposals.json + approvals-wave2.txt.
Method: script, whitespace/entity-normalized. (a) every approved panel (1-23 except 22's rejected part, 25-33): each `after` present, each `before` absent; (b) rejected panels 24, 34-37: each `before` still present; (c) every deleted sentence in `git diff -- docs` is inside an approved `before` or replaced by an added line.
Result: (a) 0 problems; (b) 0 problems; (c) 19 sentences not matched by the script, all explained by hand:
- ADR-SAG-0002 title (2 heading lines): panel 4 approved title change.
- "Negative:" label: emptied by approved panel 4 cuts (proposer: drop empty labels); Consequences replaced by arch-ai's approved line.
- ADR-SAG-0021 Defaults sentence: panel 7 before (markdown bold markers defeated the matcher).
- 15 acceptance-criteria lines: "- [ ]" checkbox prefix defeated the matcher; texts are the befores of panels 1, 12, 13, 14, 15, 17.
Not independently verified: panel 22's "only one statement" scope beyond (a)/(b); schema lines checked present by eye only.
