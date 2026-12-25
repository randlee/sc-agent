Planning question set for ANC-018: digest a160cbed5c05159dfc8dec45b016c23f9d01bb30c76bd19b9e86e1e25fa884be (canonical JSON of this override), accepted at 0.6 by anchor-runs/qual/score.py on bundle q, tournament docs/plans/phase-m/anchor-runs/loop/r1/ANC-018/tune/t-2 (oracle oracle-2.json). The tool's own `accepted` field is not the acceptance rule (loop brief). Rescored by the ai-lead seal agent on 2026-11-28: score.py re-run on both repeats of bundle q, 9/9 cases match oracle-2.json (candidate_not_applicable counted as not_applicable).

```json
{
  "questions": {
    "relevant": {
      "type": "choice",
      "instructions": "The anchor's scope is: adds or changes a test run against live agents, the selection of tests for live runs, or what triggers a live test run (for example a CI workflow job). Does `item.text` plan that work?",
      "criteria": {
        "yes": "The item plans work the scope names.",
        "no": "The item plans no work the scope names.",
        "unclear": "The item text does not let one tell."
      }
    },
    "addressed": {
      "type": "choice",
      "instructions": "The anchor's requirement is: sc-agent's integration tests are its unit tests run against live agents, triggered manually. Read `item.text` and decide whether it commits to that requirement in its own words, as a step, a constraint or a design decision. Acceptable phrasings include: 'the live job reruns the existing unit tests against real providers and is started with workflow_dispatch only'. Do not judge whether anything in the item conflicts with the requirement. A bare mention of the topic, or a plan to work on it, without the specific content is no, not unclear. An item stating that a unit test can be run against a live provider through a manual switch counts as presence. Changing which tests a live run selects, without saying the tests are the unit tests or that the run is started manually, is no.",
      "criteria": {
        "yes": "The item commits to the requirement (sc-agent's integration tests are its unit tests run against live agents, triggered manually) as a step, constraint or decision.",
        "no": "The item makes no commitment to the requirement; it is silent, only topical, or commits to something else.",
        "unclear": "The item's wording might be a commitment to the requirement, but it is ambiguous."
      }
    },
    "contradicted": {
      "criteria": {
        "no": "No step, decision or design in the item goes against the requirement; silence counts as no.",
        "unclear": "A step could be read as going against the requirement, but it is ambiguous.",
        "yes": "A step, decision or design in the item goes against the requirement."
      },
      "instructions": "The anchor requires that sc-agent's integration tests are its unit tests run against live agents, triggered manually. Does any step, decision or design in `item.text` go against that requirement, such as: a separate integration test suite, or live tests that run automatically on pull requests, pushes or a schedule? An item that is silent about the requirement does not go against it.",
      "type": "choice"
    }
  }
}
```
