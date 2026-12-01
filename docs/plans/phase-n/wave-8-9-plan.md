# Phase-n waves 8 and 9: bead plan

Poured 2026-12-01 by ai-lead from arch-ai's design `sc-agent-provider-wave-and-agent-cli-design.md` (Rand's rulings 2026-11-30 23:29-23:48 PT), read at trunk `integrate/phase-n` eb2bdfd4. Run with hexide-lite: one bead per crate. Every arrow is a live `bd` dependency, prerequisite -> dependent. Records come first. No dev work is dispatched until this plan is approved.

```mermaid
flowchart LR
  classDef rec fill:#e8eefc,stroke:#4a64b5,color:#1a2340
  classDef code fill:#f3f5f2,stroke:#5c6b5a,color:#1d241c
  subgraph 8["Wave 8 · provider rows and shared root"]
    n_1["records · w8<br/>Wave-8 records draft<br/>—"]:::rec
    n_types_12["sc-agent-types<br/>Decision::models in the trait<br/>+30"]:::code
    n_anthr_1["sc-anthropic<br/>implement models(); drop free fn<br/>±15"]:::code
    n_openai_1["sc-openai<br/>implement models(); drop free fn<br/>±15"]:::code
    n_sysone_1["sc-decision-systemone<br/>implement models(); drop free fn<br/>±15"]:::code
    n_config_11["sc-agent-config<br/>one row shape, add-only config, newest release, key rule<br/>+150 / −200"]:::code
    n_root_1["sc-agent-root (new)<br/>api(wire) table + runtime(...) assembly<br/>+150"]:::code
    n_decidr_5["decidr<br/>call sc_agent_root; delete match + assembly<br/>−60"]:::code
    n_decidr_6["sc-decidr (renamed from decidr)<br/>absorb wheel as sc_decidr; delete sc-agent-py<br/>+80 / −120"]:::code
    n_sitr_1["sc-sitr (renamed from sitr)<br/>own wheel sc_sitr<br/>+90 / −10"]:::code
    n_callers_1["in-repo Python callers<br/>sc_agent → sc_decidr / sc_sitr<br/>±40"]:::code
    n_3["records · w8<br/>naming rule record<br/>—"]:::rec
  end
  subgraph 9["Wave 9 · agent CLI"]
    n_2["records · w9<br/>Wave-9 records draft<br/>—"]:::rec
    n_schema_1["sc-agent-schema<br/>conversation_turns; core 0.1.0 → 0.2.0<br/>+60"]:::code
    n_sqlite_3["sc-agent-sqlite<br/>write/read turn rows<br/>+100"]:::code
    n_llm_8["sc-llm<br/>fork, turn bookkeeping, decision continuation<br/>+120"]:::code
    n_agent_1["sc-agent<br/>agent binary: send / --resume / --fork<br/>+200"]:::code
  end
  n_types_12 --> n_anthr_1
  n_types_12 --> n_openai_1
  n_types_12 --> n_sysone_1
  n_types_12 --> n_config_11
  n_anthr_1 --> n_root_1
  n_config_11 --> n_root_1
  n_openai_1 --> n_root_1
  n_sysone_1 --> n_root_1
  n_types_12 --> n_root_1
  n_root_1 --> n_decidr_5
  n_schema_1 --> n_sqlite_3
  n_sqlite_3 --> n_llm_8
  n_root_1 --> n_agent_1
  n_llm_8 --> n_agent_1
  n_root_1 --> n_decidr_6
  n_decidr_5 --> n_decidr_6
  n_decidr_6 --> n_sitr_1
  n_decidr_6 --> n_callers_1
  n_sitr_1 --> n_callers_1
  n_decidr_6 --> n_agent_1
```

| Bead | Crate | Work | Records | Est. changed lines |
|---|---|---|---|---|
| `agt-phase-n.1` | records · w8 | Wave-8 records draft | PR #707 (tai) | — |
| `agt-phase-n.2` | records · w9 | Wave-9 records draft | turn table, resume, fork (tai) | — |
| `agt-phase-n.types.12` | sc-agent-types | Decision::models in the trait | REQ-SAG-0612 | +30 |
| `agt-phase-n.anthr.1` | sc-anthropic | implement models(); drop free fn | REQ-SAG-0612 | ±15 |
| `agt-phase-n.openai.1` | sc-openai | implement models(); drop free fn | REQ-SAG-0612 | ±15 |
| `agt-phase-n.sysone.1` | sc-decision-systemone | implement models(); drop free fn | REQ-SAG-0612 | ±15 |
| `agt-phase-n.config.11` | sc-agent-config | one row shape, add-only config, newest release, key rule | 0102 0103 0801 0812 0813 0814 0815 | +150 / −200 |
| `agt-phase-n.root.1` | sc-agent-root (new) | api(wire) table + runtime(...) assembly | 0612, key/selection | +150 |
| `agt-phase-n.decidr.5` | decidr | call sc_agent_root; delete match + assembly | 0612 0815 | −60 |
| `agt-phase-n.schema.1` | sc-agent-schema | conversation_turns; core 0.1.0 → 0.2.0 | w9 turn table | +60 |
| `agt-phase-n.sqlite.3` | sc-agent-sqlite | write/read turn rows | w9 resume/fork | +100 |
| `agt-phase-n.llm.8` | sc-llm | fork, turn bookkeeping, decision continuation | w9 resume/fork | +120 |
| `agt-phase-n.agent.1` | sc-agent | agent binary: send / --resume / --fork | w9 records | +200 |

| `agt-phase-n.decidr.6` | sc-decidr | rename decidr; absorb the wheel as sc_decidr; delete sc-agent-py | 0612 0815, naming record | +80 / −120 |
| `agt-phase-n.sitr.1` | sc-sitr | rename sitr; own wheel sc_sitr | naming record | +90 / −10 |
| `agt-phase-n.callers.1` | tests/contract, README, CHANGELOG | sc_agent → sc_decidr / sc_sitr | naming record | ±40 |
| `agt-phase-n.3` | records · w8 | naming rule record (tai) | — | — |

Open items:
- REQ-SAG-0801, 0814 and 0815 (PR #707) fail only the judge-jev term gate; they wait on judge-jev#170.
- The lead adds `crates/sc-agent-root` to the workspace `Cargo.toml` and boundaries at end of wave-8 dev.
- Worktrees: `scratch/phase-n-wave-8` and `scratch/phase-n-wave-9`, cut from the pushed stack top at dispatch.

## Naming (Rand 2026-12-01 00:09 PT)

| Product | Package (crate + PyPI) | Binary | Import |
|---|---|---|---|
| decidr | sc-decidr | decidr | sc_decidr |
| agent | sc-agent | agent | sc_agent |
| sitr | sc-sitr | sitr | sc_sitr |

`py.12` is replaced by `decidr.6`. `sc-agent-root` and the shared `sc-agent-*` libraries keep their names. Records-first edges were removed on 2026-12-01: devs work from the draft record PRs #707 and #709 until judge-jev#170 is decided.

### Python API move inventory (from `crates/sc-agent-py/python/sc_agent/` at eb2bdfd4)

| Item today | New home |
|---|---|
| Bounds, BoxAnswer, CategoryInfo, ChoiceAnswer, NoulAnswer, ScoreAnswer, categories, request_digest, typed_answer, validate_answers | sc_decidr |
| Database, Reader, MessageRow, ResponseRow, Run, RunEntryRecord, RunEntryRow, RunRecord, RunRow, SessionRecord, database, reader | sc_decidr |
| TYPESAFE, digest, doctor, models, provider_keys | sc_decidr |
| Logger, logger, log, flush | sc_decidr and sc_sitr (open: see below) |
| `__version__` | each wheel, from its own package |
| sitr.languages, sitr.queries, sitr.query, sitr.run | sc_sitr, top level |
| `sc_agent.sitr` submodule | deleted |

### Open for arch-ai
1. Logger items: sitr shares decidr's native Logger today. Proposed: each wheel exports its own Logger/logger/log/flush over the same sc-agent-log binding.
2. Callers use `sc_agent.send`, `send_batch` and `Cancel`, which the wheel at eb2bdfd4 does not export (`.claude/skills/judge-jev/scripts/decidr_client.py:25,244,246,279`).
3. Vendored skills in .claude/.codex/.cursor (judge-jev, plan-anchoring) come from other repos. Proposed: they follow their own repos' release and are listed here, not edited: `judge-jev/scripts/decidr_client.py`, `judge-jev/scripts/jev_judge.py`, `plan-anchoring/SKILL.md`, `plan-anchoring/references/installation-and-troubleshooting.md`, `plan-anchoring/scripts/decidr_client.py`.
