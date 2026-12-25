Sealed planning question set for ANC-035 (loop round 1): digest 9a4f5cf63f06cd1be5269e6bd63c2b96e9812d0ce2a3544b04cc3e731afb583e, tournament docs/plans/phase-m/anchor-runs/loop/r1/ANC-035/tune/t-r1 (bundle `b-a1`), oracle 2da007abc981f5802b8c62ff4aa5e1fb38b123e44f3360077bfba387e129a129, accepted at 0.6 by anchor-runs/qual/score.py: 9/9 cases, both repeats, lowest deciding confidence 0.83 (tool decision TOURNAMENT.SEMANTIC_REJECTED on non-deciding relevance cells, ignored per rule). Relevance is the canonical scope question; addressed is anchor-specific (the default addressed question was not confident on the silent/topical cases: baseline 7/9); contradicted is the shipped default. First history (SUPERSEDES.md).

```json
{
  "questions": {
    "addressed": {
      "criteria": {
        "no": "The item does not state this (silent about where models come from, local models only in general, or a different rule).",
        "unclear": "The item hints at configuration-fed local models but it cannot be told whether it states this rule.",
        "yes": "The item states that code knows only the families and that models, model strings and non-default host or port come from configuration."
      },
      "instructions": "Does `item.text` state that code names only the local model families `laya` and `decider` (and at most each family's default host and port), and that the available local models, their model strings and any other host or port come from configuration? Naming a family without saying where the models and model strings come from does not count. Judge presence only; do not judge conflict.",
      "type": "choice"
    },
    "contradicted": {
      "criteria": {
        "no": "Nothing in the item text conflicts with the directive, whether or not the directive is mentioned.",
        "unclear": "The item text is ambiguous enough that it might or might not conflict with the directive.",
        "yes": "The item text states a plan, approach, or decision that cannot be reconciled with the directive in the anchor statement."
      },
      "instructions": "Does `item.text` propose doing something that `anchor.statement` rules out, or propose a different approach than the one `anchor.statement` requires? Examples of contradiction: the anchor says to start from an existing implementation and the item plans a fresh implementation; the anchor forbids a dependency and the item adds it; the anchor fixes an order of work and the item reverses it. Silence about the directive is not a contradiction. Judge conflict only.",
      "type": "choice"
    },
    "relevant": {
      "criteria": {
        "no": "The item plans no work the scope names.",
        "unclear": "The item text does not let one tell.",
        "yes": "The item plans work the scope names."
      },
      "instructions": "The anchor's scope is: adds or changes code or seeded data that names a local model family (laya, decider) or a local model, or sets where a local model's model string, host or port comes from. Does `item.text` plan that work?",
      "type": "choice"
    }
  }
}
```
