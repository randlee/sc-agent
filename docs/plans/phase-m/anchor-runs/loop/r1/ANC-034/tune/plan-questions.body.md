Sealed planning question set for ANC-034 (loop round 1): digest ab8dc1bcee7e7bbc31cb18e1daa178cfbfdbd20b234da31a883dc50eb7a4b250, tournament docs/plans/phase-m/anchor-runs/loop/r1/ANC-034/tune/t-r1 (bundle `b-a1`), oracle eaada3da8aa0f46bb228c3bdaf5e5e21ae21019420b380170493998b9a258bbf, accepted at 0.6 by anchor-runs/qual/score.py: 9/9 cases, both repeats, lowest deciding confidence 0.88 (tool decision TOURNAMENT.SEMANTIC_REJECTED on non-deciding relevance cells, ignored per rule). Relevance is the canonical scope question; addressed is anchor-specific (the default addressed question was not confident on the silent/topical cases: baseline 7/9); contradicted is the shipped default. First history (SUPERSEDES.md).

```json
{
  "questions": {
    "addressed": {
      "criteria": {
        "no": "The item does not state this (silent about keys, keys only in general, or a different rule).",
        "unclear": "The item hints at per-provider keys but it cannot be told whether it states this rule.",
        "yes": "The item states that a provider receives only its own configured key, and that a moved model uses its new provider's key."
      },
      "instructions": "Does `item.text` state that requests to a provider carry only the API key configured for that provider, including that a model moved to another provider is sent with the new provider's key and not the old provider's key? An item that only moves a model, or speaks of keys only in general, does not count. Judge presence only; do not judge conflict.",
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
      "instructions": "The anchor's scope is: adds or changes which API key is sent with a request to a provider, how a provider's key is configured or looked up, or moves a model to another provider. Does `item.text` plan that work?",
      "type": "choice"
    }
  }
}
```
