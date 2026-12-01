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
    n_decidr_6["sc-decidr<br/>rename crate decidr (binary decidr)<br/>±20"]:::code
    n_sitr_1["sc-sitr<br/>rename crate sitr (binary sitr)<br/>±20"]:::code
    n_agent_2["sc-agent (wheel)<br/>one wheel, PyPI sc-agent: sc_agent.decidr, sc_agent.sitr; delete sc-agent-py<br/>+100 / −160"]:::code
    n_callers_1["in-repo Python callers<br/>sc_agent → sc_agent.decidr<br/>±40"]:::code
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
  n_root_1 --> n_sitr_1
  n_root_1 --> n_agent_2
  n_decidr_6 --> n_agent_2
  n_sitr_1 --> n_agent_2
  n_agent_2 --> n_callers_1
  n_agent_2 --> n_agent_1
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

| `agt-phase-n.decidr.6` | sc-decidr | rename crate decidr; binary stays decidr | naming record | ±20 |
| `agt-phase-n.sitr.1` | sc-sitr | rename crate sitr; binary stays sitr | naming record | ±20 |
| `agt-phase-n.agent.2` | sc-agent | one wheel (PyPI sc-agent) with sc_agent.decidr and sc_agent.sitr; calls sc_agent_root; delete sc-agent-py | 0612 0815, naming record | +100 / −160 |
| `agt-phase-n.callers.1` | tests/contract, README, CHANGELOG | top-level sc_agent API → sc_agent.decidr | naming record | ±40 |
| `agt-phase-n.3` | records · w8 | naming rule record (tai) | — | — |

Open items:
- REQ-SAG-0801, 0814 and 0815 (PR #707) fail only the judge-jev term gate; they wait on judge-jev#170.
- The lead adds `crates/sc-agent-root` to the workspace `Cargo.toml` and boundaries at end of wave-8 dev.
- Worktrees: `scratch/phase-n-wave-8` and `scratch/phase-n-wave-9`, cut from the pushed stack top at dispatch.

## Naming (Rand 2026-12-01 00:09 and 00:14 PT)

| | decidr | agent | sitr |
|---|---|---|---|
| Rust package / CLI binary | `sc-decidr` / `decidr` | `sc-agent` / `agent` | `sc-sitr` / `sitr` |
| Python (one wheel, PyPI `sc-agent`) | `sc_agent.decidr` | `sc_agent.agent` (wave 9) | `sc_agent.sitr` |

One wheel, built by the `sc-agent` package behind a `python` feature; native module `sc_agent._native`; submodules import lazily. `sc-agent-py` is deleted and `py.12` is replaced by `agent.2`. `sc-agent-root` and the shared `sc-agent-*` libraries keep their names. Records-first edges were removed on 2026-12-01: devs work from the draft record PRs #707 and #709 until judge-jev#170 is decided.

### Python API move inventory (from `crates/sc-agent-py/python/sc_agent/` at eb2bdfd4)

| Item today | New home |
|---|---|
| Bounds, BoxAnswer, CategoryInfo, ChoiceAnswer, NoulAnswer, ScoreAnswer, categories, request_digest, typed_answer, validate_answers | sc_agent.decidr |
| Database, Reader, MessageRow, ResponseRow, Run, RunEntryRecord, RunEntryRow, RunRecord, RunRow, SessionRecord, database, reader | sc_agent.decidr |
| TYPESAFE, digest, doctor, models, provider_keys | sc_agent.decidr |
| Logger, logger, log, flush | sc_agent.decidr (one native module, shared with sitr as today) |
| sitr.languages, sitr.queries, sitr.query, sitr.run | sc_agent.sitr (unchanged) |
| `__version__` | sc_agent, from package sc-agent |
| `__init__.pyi`, `_native.pyi`, `py.typed`, `templates/consumer.py.j2` | crates/sc-agent/python |

### Other repos (not edited here)
judge-jev and plan-anchor change their dependency from `sc-decidr` to `sc-agent` in their own releases. Their vendored skills in this repo follow those releases: `.claude`/`.codex`/`.cursor` `skills/judge-jev/scripts/{decidr_client.py,jev_judge.py}`, `skills/plan-anchoring/{SKILL.md,references/installation-and-troubleshooting.md,scripts/decidr_client.py}`.

### Callers on the old API (other repos' releases)
These call `sc_agent.send`, `send_batch` and `Cancel` from the older wheel (0.3.0); the current API is the `Run` class. They migrate to `sc_agent.decidr.Run` in judge-jev's and plan-anchor's own releases, together with the `sc-decidr` → `sc-agent` dependency change. No compatibility shim (arch-ai, 2026-12-01).

- `.claude/skills/judge-jev/scripts/decidr_client.py:25,244,246,268,279`
- `.claude/skills/judge-jev/scripts/jev_judge.py:1003`
- `.claude/skills/plan-anchoring/scripts/decidr_client.py:25,244,246,268,279`
- `.codex/skills/judge-jev/scripts/decidr_client.py:25,244,246,268,279`
- `.codex/skills/judge-jev/scripts/jev_judge.py:1003`
- `.codex/skills/plan-anchoring/scripts/decidr_client.py:25,244,246,268,279`
- `.cursor/skills/judge-jev/scripts/decidr_client.py:25,244,246,268,279`
- `.cursor/skills/judge-jev/scripts/jev_judge.py:1003`
- `.cursor/skills/plan-anchoring/scripts/decidr_client.py:25,244,246,268,279`
