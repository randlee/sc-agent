Sealed planning question set for ANC-019: digest 763ab078d9ea03871b60ee6a74a75a3d331e9f6fa60a8f6d681980f0d8b3d708, loop round 1 docs/plans/phase-m/anchor-runs/loop/r1/ANC-019/base (frozen test set oracle.frozen.json, scored by anchor-runs/qual/score.py at 0.6, both repeats).

```json
{
  "questions": {
    "addressed": {
      "criteria": {
        "no": "The item text does not state the directive's specific requirement, even if it mentions the same topic or changes the same file.",
        "unclear": "The item text partly states the requirement but leaves out a detail needed to tell whether the directive is carried.",
        "yes": "The item text itself states the directive's specific requirement (for example the exact limit, starting point, method or constraint), as a step, constraint or decision."
      },
      "instructions": "Does `item.text` itself state the specific requirement in `anchor.statement` (the same limit, starting point, method or constraint) as something the item does or keeps? Naming the topic, changing the same file, or referring to supported values without stating the required one does not count. Judge presence of the requirement only, not conflict.",
      "type": "choice"
    },
    "contradicted": {
      "criteria": {
        "no": "Nothing in the item text conflicts with the directive, whether or not the directive is mentioned.",
        "unclear": "The item text might or might not conflict with the directive; it is too ambiguous to tell.",
        "yes": "The item text states a plan, decision, support claim or exception that cannot be reconciled with the directive."
      },
      "instructions": "Does `item.text` plan or declare something that `anchor.statement` rules out: a different value, a looser or reversed constraint, a support claim outside what the directive allows, or an exception the directive does not grant? Silence about the directive is not a contradiction. Judge conflict only.",
      "type": "choice"
    },
    "relevant": {
      "criteria": {
        "no": "The item plans no work the scope names.",
        "unclear": "The item text does not let one tell.",
        "yes": "The item plans work the scope names."
      },
      "instructions": "The anchor's scope is: edits pyproject.toml requires-python, Python version checks, CI Python matrices or script interpreter guards. Does `item.text` plan that work?",
      "type": "choice"
    }
  }
}
```
