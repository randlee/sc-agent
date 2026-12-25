Planning question set for ANC-032: digest 2fe9144521f5098fde8991bd0745aef31711968922900f74a88d8884611083c1 (canonical JSON of this override), accepted at 0.6 by anchor-runs/qual/score.py on bundle q, tournament docs/plans/phase-m/anchor-runs/loop/r1/ANC-032/tune/t-2 (oracle oracle-2.json). The tool's own `accepted` field is not the acceptance rule (loop brief). Rescored by the ai-lead seal agent on 2026-11-28: score.py re-run on both repeats of bundle q, 10/10 cases match oracle-2.json (candidate_not_applicable counted as not_applicable).

```json
{
  "questions": {
    "relevant": {
      "type": "choice",
      "instructions": "The anchor's scope is: adds or edits CREATE TABLE or ALTER TABLE SQL, a migration, or a schema-version constant or column for a tool's tables (judge-jev, plan-anchor or another tool); states or changes how a tool's tables are versioned relative to the core schema version; adds or edits SQL, table definitions or schema-version code in crates/sc-agent-py. A change only to core tables or the core schema version, touching no tool's table and not crates/sc-agent-py, is out of scope. Does `item.text` plan that work?",
      "criteria": {
        "yes": "The item plans work the scope names.",
        "no": "The item plans no work the scope names.",
        "unclear": "The item text does not let one tell."
      }
    },
    "addressed": {
      "criteria": {
        "no": "The item does not state that; it is silent on versioning, only topical, or commits to something else.",
        "unclear": "The item's wording might state it, but it is ambiguous.",
        "yes": "The item states that a tool's tables have their own schema version separate from the core schema version."
      },
      "instructions": "Requirement: each tool's tables carry their own schema version, independent of the core schema version, and no table definition is in sc-agent-py. Does `item.text` commit, in its own words, to giving a tool's tables a schema version separate from the core schema version (for example 'judge-jev's tables have their own schema version, separate from the core schema version')? Do not judge conflict. Mentioning the topic, or adding a table without saying how it is versioned, is no.",
      "type": "choice"
    },
    "contradicted": {
      "criteria": {
        "no": "No step does that; silence or unrelated work counts as no.",
        "unclear": "A step could be read that way, but it is ambiguous.",
        "yes": "A step ties a tool's table version to the core version, or defines a table in sc-agent-py."
      },
      "instructions": "The anchor requires: each tool's tables carry their own schema version, independent of the core schema version; no table definition is in crates/sc-agent-py. Does any step in `item.text` go against this, for example versioning a tool's tables with the core schema version, dropping a tool's own version, or defining a table in sc-agent-py? Moving a table out of sc-agent-py does not go against it. Silence is not a conflict.",
      "type": "choice"
    }
  }
}
```
