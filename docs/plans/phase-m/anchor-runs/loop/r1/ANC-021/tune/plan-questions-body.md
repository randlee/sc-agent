Planning question set for ANC-021: digest 59821ef66798ae25e220f6ac3addee630dca12f63866ef2f527d7edb22196efc (canonical JSON of this override), accepted at 0.6 by anchor-runs/qual/score.py on bundle q, tournament docs/plans/phase-m/anchor-runs/loop/r1/ANC-021/tune/t-1 (oracle oracle-1.json). The tool's own `accepted` field is not the acceptance rule (loop brief). Rescored by the ai-lead seal agent on 2026-11-28: score.py re-run on both repeats of bundle q, 9/9 cases match oracle-1.json (candidate_not_applicable counted as not_applicable).

```json
{
  "questions": {
    "relevant": {
      "type": "choice",
      "instructions": "The anchor's scope is: adds or changes code in any crate under crates/. Does `item.text` plan that work?",
      "criteria": {
        "yes": "The item plans work the scope names.",
        "no": "The item plans no work the scope names.",
        "unclear": "The item text does not let one tell."
      }
    },
    "addressed": {
      "criteria": {
        "no": "The requirement is absent from the item text.",
        "unclear": "Something resembling the requirement appears, but whether it is the requirement cannot be determined.",
        "yes": "The requirement is present in the item text, in any wording."
      },
      "instructions": "Is the specific requirement of `anchor.statement` present in `item.text`? The requirement is that the sprint bead names the crate and layer each change lands in, and that layer is the lowest layer whose crates all use the change. Examples of presence: 'puts the retry helper in sc-agent-types, layer 1, because both sc-anthropic and sc-openai use it', 'lands in sc-llm (layer 2), the lowest layer used by all callers'. Being about the same area, or doing the opposite, is not presence. A bare mention of the topic, or a plan to work on it, without the specific content is no, not unclear.",
      "type": "choice"
    },
    "contradicted": {
      "criteria": {
        "no": "Nothing in the item breaks the requirement, whether or not the item mentions it.",
        "unclear": "The item plans something that might break the requirement, but the text does not settle it.",
        "yes": "The item plans something that breaks the requirement, for example: placing shared code in a higher crate and copying it to siblings, placing a change used by several crates above the lowest common layer, or not placing code by layer at all while duplicating it."
      },
      "instructions": "Does `item.text` plan something that breaks `anchor.statement` (the sprint bead names the crate and layer each change lands in, and that layer is the lowest layer whose crates all use the change)? Breaking it means, for example: placing shared code in a higher crate and copying it to siblings, placing a change used by several crates above the lowest common layer, or not placing code by layer at all while duplicating it. Silence about the requirement is not a conflict, and an item that merely does not mention it answers no. Judge conflict only.",
      "type": "choice"
    }
  }
}
```
