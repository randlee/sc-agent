Sealed planning question set for ANC-001 (loop round 1 restart): digest aa60bbc0faebf5e9219569b33f224ca4643cfcc068276970386ab68e77396dad, tournament docs/plans/phase-m/anchor-runs/loop/r1/ANC-001/tune/t2 (bundle `adef_c2`), oracle file tune/oracle-r2.json, accepted at 0.6 by anchor-runs/qual/score.py: 9/9 cases, both repeats, lowest deciding confidence 0.76 (tool decision TOURNAMENT.SEMANTIC_REJECTED on non-deciding relevance answers, ignored per rule). Supersedes 8e9e29b0... (tune/SUPERSEDES.md). Requires ANC-001 v3 fixtures.

```json
{
  "questions": {
    "contradicted": {
      "criteria": {
        "no": "The item plans nothing the statement rules out, whether or not it mentions the directive.",
        "unclear": "The item is ambiguous enough that it might plan a code-fixed `jev`.",
        "yes": "The item plans to fix `jev` to a model in code or to require a code change for a newer Jev model."
      },
      "instructions": "Does `item.text` plan something `anchor.statement` rules out: making `jev` resolve to a fixed model in code, or requiring a code change before callers get a newer Jev model? A config file that sets another default, which `jev` then uses, is permitted, not ruled out. Silence is not a contradiction. Judge conflict only.",
      "type": "choice"
    },
    "relevant": {
      "criteria": {
        "no": "The item plans no work the scope names.",
        "unclear": "The item text does not let one tell.",
        "yes": "The item plans work the scope names."
      },
      "instructions": "The anchor's scope is: adds or changes model resolution, the model table or the jev alias in sc-agent or decidr. Does `item.text` plan that work?",
      "type": "choice"
    }
  }
}
```
