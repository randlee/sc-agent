# Decision: One sc-observability Logger per process, owned by the entry point; general logs and the session database are kept apart

**Status:** Approved  
**Version:** 0.11.0  
**Created:** 2026-11-18  
**Last Updated:** 2026-12-25  
**Owner:** Rand Lee  
**Decision Date:** 2026-11-19  

---

## ADR-SAG-0021: One sc-observability Logger per process, owned by the entry point; general logs and the session database are kept apart

**Status:** Approved  

### Related Documents

**Requirements:**

- REQ-SAG-0003
- REQ-SAG-0004
- REQ-SAG-0005
- REQ-SAG-0008

**Architecture Decisions:**

- ADR-SAG-0019
- ADR-SAG-0020

### Context

sc-agent logs through sc-observability. The `decidr` CLI, the `sitr` CLI and the sc-decidr wheel already link the sc-observability crate. Two kinds of log exist: the general log (diagnostics, searched for issues) and session logs (the long-term record of every successful model query and its response, written to the SQLite database in ADR-SAG-0023 for later analysis).

**Problem Statement:**

Every general-log record of a process must reach one Logger that the process's entry point owns, and every log must land at a fixed, known path, with session logs never mixed with general logs.

### Decision

**One Logger per process, owned by the entry point.** The entry point is the CLI's `main`, or, for a Python app, its sc-compose generated client. The entry point obtains one sc-observability `Logger`, keeps it for the life of the process and gives it to each Run it creates (ADR-SAG-0019 decision 14); the Run passes it to every decision call, flushes it after each call and on exit, and never shuts down a Logger it borrowed. The generated client never closes the Logger; closing a Run (ADR-SAG-0019 decision 14) leaves the Logger open. A Python program without a generated client may call `sc_agent.send` or `sc_agent.send_batch` directly, as 0.4.1 allowed; when it passes no `general_log`, the call opens the Logger of its `tool` and closes it before it returns. Library code never forwards records to Python `logging`.

**The wheel exposes the crate's Logger.** Python may write its own records to it and gives it to the Run of its sc-agent calls; Rust receives its own Logger object back, so no record crosses a bridge and the process has one queue.

**Session log.** The session log is always on and is not configurable. No Logger sits between sc-agent and the session sink, and the session sink never receives a general-log record. Composition roots construct the SQLite driven adapter and inject it through the `SessionLog` port. Public CLI and Python calls expose no session-sink override or session Logger.

**Paths.** The log root is `~/.sc-agent`. One function returns a CLI's log root. The CLIs and the wheel call that function; nothing else computes a log path.

| Entry point | General log |
|---|---|
| `decidr` CLI | `logs/decidr.log.jsonl` |
| `sitr` CLI | `logs/sitr.log.jsonl` |
| `plan-anchor` (generated client) | `logs/plan-anchor.log.jsonl` |
| `judge-jev` (generated client) | `logs/judge-jev.log.jsonl`, holding its decidr and sitr records |

A wheel is not an entry point and has no row (REQ-SAG-0008).

**sitr from Python.** A process that calls both the decision API and sitr imports sitr as `sc_agent.sitr` from the sc-decidr wheel, so it has one Logger. The standalone `sitr` wheel (ADR-SAG-0005) shares nothing at runtime with the sc-decidr wheel and serves processes that use sitr alone. Every entry point has a row and every cell is filled. The table is updated when an entry point is added.

**Key Principles:**

- One process, one general Logger, one queue, owned by the entry point; session rows and link records go through sc-agent's session sink, never the general Logger.
- General logs are written under the `logs` folder. The session database (ADR-SAG-0023) is one file outside that folder.
- A session is never filed under a guessed project/phase.

### Rationale

The entry point is the only code that knows the process's lifetime, so it is the only correct owner of the Logger: it obtains the Logger before the first general-log record and flushes after each call. Exposing the crate's own Logger from the wheel keeps one copy and one queue in the process and needs no Python package. Fixed paths keep every log in one known place for audit. The session log is the record of every successful Jev query from every tool, so it cannot be turned off and is never rotated. ADR-SAG-0023 keeps its rows indefinitely, in one database per computer.

### Consequences

**Positive:**

- Each process has one Logger and one queue, so no record crosses a bridge or is duplicated.
- Without configuration, every general log is under `~/.sc-agent/logs/` and the session database is `~/.sc-agent/sessions.sqlite3`, so an audit finds both.

**Negative:**

- Every caller must supply a project/phase before its first request.

### Alternatives Considered

#### Alternative 1: Python creates the Logger from the `sc-observability` Python package

**Description:**

The client imports `sc_observability`, creates a Logger, and sc-agent calls its `log(LogEvent)` through Python.

**Why Rejected:**

It adds a Python dependency for a crate the wheel already contains, a second copy of sc-observability in the process, and a bridge for every record.

#### Alternative 2: The library opens its own Logger when none is injected, and the CLI opens another

**Description:**

Each layer opens and closes loggers as it needs them.

**Why Rejected:**

Several owners of one file handle; records are lost or duplicated on interrupt. The entry point owns the Logger.

#### Alternative 3: sitr only in a separate wheel

**Description:**

Ship sitr only in its own Python wheel, with no `sc_agent.sitr` in the sc-decidr wheel.

**Why Rejected:**

Each wheel carries its own copy of sc-observability, so a process loading both cannot inject one Logger into both without a bridge. `sc_agent.sitr` gives such a process one Logger; the standalone `sitr` wheel remains for processes that use sitr alone.

#### Alternative 4: Log root as a configuration setting

**Description:**

`log_root` in the configuration files and on the command line.

**Why Rejected:**

Not requested. Logs live in one known place; tests use `<CLI>_LOG_ROOT`.
