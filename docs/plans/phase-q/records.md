# Record changes phase-q needs

The first draft named one sentence of ADR-SAG-0023. Reading every sc-agent record for "verdict", "consumer logic" and "result tables" showed that three records rule out the shared code. Each needs Rand's approval before its text changes.

## ADR-SAG-0023: common result tables

| Now | Proposed |
| --- | --- |
| Each tool declares its own tables and schema version, independently of the core and other tools. | *(unchanged, then add)* Judging results are the exception: every tool writes them to one common set of result tables, which has its own owner name and schema version. |
| Shipped core table SQL lives only in `sc-agent-schema`. | Shipped core and common result table SQL lives only in `sc-agent-schema`. |
| A tool defines and versions its own result tables in this database. | A tool defines and versions its own tables in this database, other than the common result tables. |
| The core defines no tool result tables (ANC-031, ANC-032). | The core session schema defines no result tables (ANC-031, ANC-032). |

"The Python wheel contains no table definitions" stays true and unchanged: the wheel registers SQL that `sc-agent-schema` holds.

## ADR-SAG-0019 decision 1: shared verdict rules

| Now | Proposed |
| --- | --- |
| Every consumer concern except prompt authoring and result interpretation belongs in the sc-decidr wheel: ... (decision 8). | *(unchanged, then add)* The judging rules that several consumers share are the exception: the wheel's module `sc_agent.judging` holds them, outside the consumer template. |
| The public names are those of `sc_agent.decidr` (...), those of `sc_agent.sitr`, and ... | The public names are those of `sc_agent.decidr` (...), those of `sc_agent.sitr`, those of `sc_agent.judging`, and ... |

## REQ-SAG-0018: no change

"The consumer module MUST NOT contain consumer logic." The first draft put the verdict rules in the consumer template and would have broken this. They go into `sc_agent.judging` instead. The rendered client only imports them.

## Consumer records

- plan-anchor (runt, Raptor over all 50 records; four texts, no obligation changes):
  - REQ-PA-0010, REQ-PA-0013 and REQ-PA-0089, Definitions: "its result rows in plan-anchor's tables in the sc-decidr session database" becomes "its result rows in the common result tables in the sc-decidr session database, identified by plan-anchor's tool name".
  - ADR-PA-0017: "Plan-anchor's records are rows of its own append-only tables in the sc-decidr session database, one database per computer." becomes "Plan-anchor's records are rows of the common append-only result tables in the sc-decidr session database, one database per computer, identified by plan-anchor's tool name."
- judge-jev, common tables (sensus, Raptor over all 53 records): five sentences in ADR-JEV-0007, ADR-JEV-0011 and REQ-JEV-0208. "judge-jev's tables" and `judge_jev_results` become the common result tables. Texts: `/Users/randlee/.config/atm/share/judge-jev/phase-q-tables/proposed-record-edits.md`. They build on judge-jev PR #226, which must land first.
- judge-jev, run triples and unused ports (logik, agt-waz8p.27): ADR-JEV-0006, 0007 and 0008 and one clause in `docs/cli.md`. Texts: `/Users/randlee/.config/atm/share/judge-jev/hotfix-27/record-text-proposal.md`.
