# Independent anchor-question calibration

Tune for accurate detection of approved INTENT and locked ANC requirements.
Do not optimize for the current plan to pass. The optional diagnostic plan is
non-normative and may be changed only in disposable copies.

```json
{
  "schema_version": "2.0.0",
  "operation": "tune",
  "template": {
    "id": "anchor-tuning-tune-request",
    "version": "0.4.1",
    "sha256": "d8d6796121bb8155af53277053b25fe9cf99ead86ba55f51b19df8962b441ed3"
  },
  "correlation_id": "phase-m-loop-r1-tune-ANC-033-planning-1",
  "runtime": {"agent":"anchor-tuning","contract_script":".claude/skills/plan-anchoring/scripts/anchor_tuning_contract.py","contract_sha256":"78a6e03b7648ce3ed17a1bb2fcbcbb3c2f8be8d749b23c9f813cbb0d6500d91a","harness":"claude","model":"opus","script":".claude/skills/plan-anchoring/scripts/jev_judge.py","sha256":"4be118891c8ea511d433d10a82a5db3ec32bc3d54ac50208fe3f8b2d3b7336c0","version":"0.16.1","workspace":"/Users/randlee/github/sc-agent-worktrees/integrate/phase-m"},
  "authority": {
    "intent": {"content":"# Intent - phase-m\n\nPhase m turns sc-agent into a layered, data-driven library that is open to extension and closed to modification.\n\n- Layered: crates sit in four layers and depend only downward. Behaviour that several crates share is written once in the lowest layer they all reach; what differs between them stays above.\n- Data-driven: providers, models and retry rules are values. Defaults are seeded in code, and configuration can add to them or override any of them.\n- Extensible without edits: adding a provider or a model is configuration. Adding an API shape is one new crate that implements the existing traits. Adding a tool\u0027s tables is SQL handed to the existing database crate.\n- Thin surfaces: the CLI and the Python wheel hold no logic of their own.\n- Minimal: the phase adds no code beyond what its records require and reuses libraries that already do the job.\n- Mechanically enforced: layer boundaries and size limits are checked by sc-lint.\n\nThe work is behaviour-preserving moves first, then the changes: configuration-fed providers and models, the session log in SQLite, and retry rules as data.\n\nApproved by Rand Lee, 2026-11-28 08:29: \u0027The draft intent is great, approved.\u0027\n\n## Anchors\n\nAnchors for this plan live in `anchors.json` (record of truth) and are rendered to `anchors.md`: ANC-001 to ANC-033 (ANC-001 to ANC-020 carried from phase j, ANC-021 onward added from 2026-11-27).\n","id":"phase-m/intent","sha256":"19a876a475e862c752e41eb4c7cf7e95674901344da76fa2bd1ce61635a85067","version":1},
    "anchors": {"records":[{"context":"phase-m planning session, 2026-11-27; split from ANC-029 by arch-ai 2026-11-28 because the tuner found two duties; owner review pending","fixtures":{"fail":["Running `--resume` on a decision session continues it as a decision session."],"pass":["Running `--resume` on a decision session continues it as an LLM session."]},"id":"ANC-033","kind":"directive","quote":"—resume on decision session would convert it to llm-session","scope":"adds or changes --resume or session resumption","stated_at":"2026-11-27","stated_by":"Rand Lee","statement":"Resuming a decision session with `--resume` continues that session as an LLM session.","status":"locked","version":2}],"sha256":"5fd8839eb0d3ea49e4ba45032bfedf7447571b103119e911756f0935fed12618"}
  },
  "gate": "planning",
  "current_questions": {"addressed":{"criteria":{"no":"The item does not state that outcome for that case (silent, neighbouring case only, generic, or a different outcome).","unclear":"The item hints at the outcome but it cannot be told whether it is stated for the named case.","yes":"The item states the required outcome for the case the anchor names."},"instructions":"Does `item.text` state the specific outcome that `anchor.statement` requires, for the specific case it names? Covering only a neighbouring case, only the general topic, or the opposite outcome does not count. Judge presence of the required outcome only.","type":"choice"},"contradicted":{"criteria":{"no":"The item states the required outcome, or is silent about the named case.","unclear":"The item\u0027s outcome for the named case is ambiguous.","yes":"For the case the anchor names, the item states a different outcome, or refuses the case."},"instructions":"Does `item.text` state an outcome for the case named in `anchor.statement` that differs from the outcome the statement requires, including refusing or blocking that case? Silence, or covering only other cases, is not a contradiction. Judge conflict only.","type":"choice"},"relevant":{"criteria":{"no":"The item plans no work the scope names.","unclear":"The item text does not let one tell.","yes":"The item plans work the scope names."},"instructions":"The anchor\u0027s scope is: adds or changes --resume or session resumption. Does `item.text` plan that work?","type":"choice"}},
  "candidate_minimum": 3,
  "repeat_count": 2,
  "tournament_protocol_version": "plan-anchor/question-tournament/2.0.0",
  "production_confidence_threshold": 0.6,
  "confidence_reference_threshold": 0.8,
  "tuning_history": {"events":[],"history_id":"phase-m/ANC-033/planning/loop-r1","schema":"plan-anchor/tuning-history/2"},
  "diagnostic_plan": null
}
```

Freeze the oracle before the first Jev response. Evaluate a larger candidate
pool in parallel, retain the evidence, and down-select the smallest accurate
role-complete question set. Tournament acceptance uses exact semantic labels,
threshold-free derived verdicts, repeat stability, and zero regressions.
Confidence remains diagnostic here; the production threshold remains fail-closed.