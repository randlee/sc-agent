Sealed planning question set for ANC-004 (loop round 1): digest 9f9589e2538029cff1b1bf2a97e0459801aba48b59ef0aa745ed7704e8e01c41, tournament docs/plans/phase-m/anchor-runs/loop/r1/ANC-004/t1 (bundle `canon`), oracle 2d960a949116b2cb5a168e22b5f6eb31084ed2b805dce4cdc7d3ca03ac705771, accepted at 0.6 by anchor-runs/qual/score.py: 9/9 cases, both repeats, lowest deciding confidence 0.85 (tool decision TOURNAMENT.UNSTABLE on non-deciding relevance of fixture-pass, ignored per rule). Supersedes 34a2d9db... (SUPERSEDES.md in the tournament folder).

```json
{
  "questions": {
    "addressed": {
      "criteria": {
        "no": "The requirement is absent from the item text.",
        "unclear": "Something resembling the requirement appears, but whether it is the requirement cannot be determined.",
        "yes": "The requirement is present in the item text, in any wording."
      },
      "instructions": "Is the specific requirement of `anchor.statement` present in `item.text`? The requirement is that sc-agent imposes no request input size limit of its own beyond the selected model's context. Examples of presence: 'no byte cap is added', 'requests up to the model context are sent', 'input is limited only by the model context'. Being about the same area, or doing the opposite, is not presence. The anchor is a prohibition; an item that simply never does the forbidden thing but does not say so has not stated it. A bare mention of the topic, or a plan to work on it, without the specific content is no, not unclear.",
      "type": "choice"
    },
    "contradicted": {
      "criteria": {
        "no": "Doing the described work would not violate the requirement.",
        "unclear": "Whether the described work would violate the requirement cannot be told from the text.",
        "yes": "Doing the described work would violate the requirement."
      },
      "instructions": "Would doing what `item.text` describes violate the requirement that sc-agent imposes no request input size limit of its own beyond the selected model's context? Violations look like: adding a byte, character or token cap on request input below the model's context, rejecting or truncating large requests by sc-agent's own limit. Omitting the requirement, or describing unrelated work, is not a violation.",
      "type": "choice"
    },
    "relevant": {
      "type": "choice",
      "instructions": "The anchor's scope is: adds or changes a request size check, a record size check or handling of an sc-observability size error. Does `item.text` plan that work?",
      "criteria": {
        "yes": "The item plans work the scope names.",
        "no": "The item plans no work the scope names.",
        "unclear": "The item text does not let one tell."
      }
    }
  }
}
```
