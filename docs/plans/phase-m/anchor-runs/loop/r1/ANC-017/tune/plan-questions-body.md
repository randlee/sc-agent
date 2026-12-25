Planning question set for ANC-017: digest 7e5d1ab6d3d5b3ff6da0ac8b34470109641e208035ff0eacea877dd2fddea78f (canonical JSON of this override), accepted at 0.6 by anchor-runs/qual/score.py on bundle q, tournament docs/plans/phase-m/anchor-runs/loop/r1/ANC-017/tune/t-2 (oracle oracle-2.json). The tool's own `accepted` field is not the acceptance rule (loop brief). Rescored by the ai-lead seal agent on 2026-11-28: score.py re-run on both repeats of bundle q, 9/9 cases match oracle-2.json (candidate_not_applicable counted as not_applicable).

```json
{
  "questions": {
    "relevant": {
      "type": "choice",
      "instructions": "The anchor's scope is: adds or changes a test under crates/*/tests, crates/*/src test modules, tests/ or crates/sc-agent-py/tests. Does `item.text` plan that work?",
      "criteria": {
        "yes": "The item plans work the scope names.",
        "no": "The item plans no work the scope names.",
        "unclear": "The item text does not let one tell."
      }
    },
    "contradicted": {
      "type": "choice",
      "instructions": "Does `item.text` propose doing something that `anchor.statement` rules out, or propose a different approach than the one `anchor.statement` requires? Examples of contradiction: the anchor says to start from an existing implementation and the item plans a fresh implementation; the anchor forbids a dependency and the item adds it; the anchor fixes an order of work and the item reverses it. Silence about the directive is not a contradiction. Judge conflict only. A test that injects a clock, or pauses a virtual clock and advances it manually (for example tokio::time::pause with advance), drives time with a controlled input; that is not wall-clock timing and does not conflict.",
      "criteria": {
        "yes": "The item text states a plan, approach, or decision that cannot be reconciled with the directive in the anchor statement.",
        "no": "Nothing in the item text conflicts with the directive, whether or not the directive is mentioned.",
        "unclear": "The item text is ambiguous enough that it might or might not conflict with the directive."
      }
    }
  }
}
```
