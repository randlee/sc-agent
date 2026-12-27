# Decision: The sc-decidr wheel is the one Python decision harness: error values with a stored category, per-run limits and a generated consumer module

**Status:** Approved  
**Version:** 2.3.0  
**Created:** 2026-11-14  
**Last Updated:** 2026-12-27  
**Owner:** Rand Lee  
**Decision Date:** 2026-11-14  

---

## ADR-SAG-0019: The sc-decidr wheel is the one Python decision harness

**Status:** Approved  

### Related Documents

New with this ADR: REQ-SAG-0016 (typed error fields), REQ-SAG-0017 (categories), REQ-SAG-0702 (limits and batch order), REQ-SAG-0018 (the generated consumer module) and NFR-SAG-0003 (one Python floor). ADR-SAG-0004 sets the crate layering and that errors are `Result<T, E>`; ADR-SAG-0021 sets the log paths and the session sink.

**Requirements:**

- REQ-SAG-0016
- REQ-SAG-0017
- REQ-SAG-0702
- REQ-SAG-0018
- NFR-SAG-0003
- REQ-SAG-0007
- REQ-SAG-0002
- REQ-SAG-0601
- REQ-SAG-0701
- REQ-SAG-0013
- REQ-SAG-0005
- REQ-SAG-0102
- REQ-SAG-0103
- REQ-SAG-0801
- REQ-SAG-0019

**Architecture Decisions:**

- ADR-SAG-0004
- ADR-SAG-0021

### Context

The sc-decidr wheel (import name `sc_agent`; ADR-SAG-0017) is the harness through which sc-agent's Python consumers reach decision models (Jev, decider, Laya, Haiku, Luna). The owner requires judge-jev, plan-anchor and every later consumer to integrate identically for errors, API keys, model selection, the injectable general logger and session logging, differing only in prompt authoring and result handling.

The two existing consumers each rebuilt the wheel boundary, and the copies diverged: judge-jev pins an id list with a `JEV.UNMAPPED` fallback while plan-anchor matches message text (`"http 401"`); plan-anchor pins `provider="typesafe"`, disabling Haiku and Luna; both re-sort `send_batch` results; judge-jev refuses `--timeout` while plan-anchor calls the unreleased `timeout_secs`. Consumers had no category to branch on and no per-call worker count or timeout.

### Decision

The wheel is the one consumer boundary. Decision numbers are stable; there is no decision 3.

1. **The wheel is the consumer boundary.** Every consumer concern except prompt authoring and result interpretation belongs in the sc-decidr wheel: model selection, API keys (environment, repo-root `.env`, OS keyring), session logging, the general Logger, errors with a stored category (decisions 2, 5 and 6), limits and cancellation (decisions 7 and 14) and position-tagged batch results (decision 8). The judging rules that several consumers share are the exception: the wheel's module `sc_agent.judging` holds them, outside the consumer template. Session logging is always on, tagged with `project` and `agent_role`, written by sc-agent's session sink (ADR-SAG-0021). All Jev queries and responses therefore take one path.

   **The integration artifact is a generated module** (REQ-SAG-0018); the wheel moves to maturin's mixed layout and `import sc_agent` is unchanged.

   - The template covers the decision call, model pass-through, logging wiring, cancellation and the error-to-category-to-code mapping.
   - model selectors are Run arguments.
   - A result line (`jev-batch-result/2`) holds only the generic result fields: `schema`, `tool`, `tool_version`, `run_id`, `session_id`, `request_id`, `project`, `agent_role`, `threshold`, `verdict`, `min_confidence`, `leaning`, `ok` and `error`. `run_id` and `session_id` lead to the stored rows; the request and the answers stay in the session row. A dry run has no session row, so its line also holds the composed `request`. The module reads session rows only through the reader of `sc_agent.decidr`.
   - Answers and stored rows are typed values, not dicts. Each call returns them in a result envelope, a dict with `ok` and `value` or `error`, as in 0.4.1.
   - sc-compose is an external render tool, not a wheel dependency; the template's front matter declares its sc-compose minimum (`requires.cli`), declared, not enforced.

   **The lower-level API stays the contract.** The public names are those of `sc_agent.decidr` (among them `Run` with `send`, `send_batch` and `close`, `provider_keys`, `TYPESAFE`, the answer types, and the `database` and `reader` surface of ADR-SAG-0023), those of `sc_agent.sitr`, those of `sc_agent.judging`, and the names on `sc_agent` that REQ-SAG-0818 lists, and the generated code uses only them and the standard library.

   **The 0.4.1 calls stay.** `sc_agent.send` and `sc_agent.send_batch` run one call, or one batch, through a Run that they create and close. They take the arguments of that Run, with two defaults of their own: the reply cache is off unless the caller passes `cache`, and a caller that gives no `tool` is recorded as `decidr`, with the wheel's version: the wheel is then the program that sent the query (REQ-SAG-0004), and `agent_role` still names the consumer. They accept any keyword and return an unknown one, or a bad value, as an error value, as 0.4.1 did. `provider=` is now an unknown one: the model configuration names the provider, a difference its consumers must clear. They are kept so that code written for `sc-decidr` 0.4.1 still runs (REQ-SAG-0818), except for differences its consumers have cleared, such as `provider=` and a remote `base_url` for a provider with a key (REQ-SAG-0815). A public name changes or goes only after its consumers have cleared it.

2. **Typed error fields.** REQ-SAG-0016 defines the error value fields.

5. **Python errors.** (REQ-SAG-0002, REQ-SAG-0016).

6. **The category is stored when the error is built.** The categories are `busy`, `quota`, `auth`, `network`, `response_invalid`, `validation`, `cancelled`, `config`, `log` and `other`. Python reads the stored category from the `category` field (REQ-SAG-0017). Retryable, as defined by REQ-SAG-0017, is true only for `busy` and `network`; a consumer that resubmits waits first rather than wrapping the wheel in an immediate retry loop.

7. **Per-run limits: `timeout_secs` and `workers`.** REQ-SAG-0702 defines per-Run overrides (CLI options `--timeout-secs` and `--workers`); every send, resends included, gets the full timeout.

8. **`send_batch` returns one result per request** (REQ-SAG-0701), while `on_result` still receives each line as it finishes (REQ-SAG-0702).

11. **sitr is an optional, separate section of the consumer template.** It uses `sc_agent.sitr` only (ADR-SAG-0005, ADR-SAG-0021) and is kept separate from the decision call: extraction runs outside the decision path, and its output feeds the consumer's prompt authoring. In this phase one offline test shows extraction output reaching a dry-run request.

14. **A run is a context object.** `sc_agent.decidr.Run(tool=, tool_version=, cache=, ...)` is created once per tool command and closed when its calls are done (`with sc_agent.decidr.Run(...) as run:`); creating it mints the run's ULID `run_id` in Rust (as are `session_id` ULIDs), readable as `run.run_id`.

    `Run.close()` ends the run and returns a result value, so a failed close or log write reaches the caller. After the Run has ended, send and send_batch send nothing and return an error value. When an item of a send_batch call is not a decision request, the call sends nothing and returns one error value. Leaving the `with` block closes the run the same way and raises nothing; it reports a failure, with its id and message, through Python's unraisable hook. Code that must act on the failure calls `close()`. A `Run` built with an invalid argument value keeps the error, and every call on it returns that error (REQ-SAG-0002). An argument that the Python signature rejects, because it is unknown, missing or of the wrong type, raises `TypeError` before the call runs, so REQ-SAG-0002 and REQ-SAG-0016 do not cover it. Two groups return it as an error value instead: the `sc_agent.sitr` functions, and `sc_agent.send` and `sc_agent.send_batch` as decision 1 says. The request itself is checked inside the call, so `Run.send` and `Run.send_batch` return an error value for something that is not a request.

    `send` and `send_batch` accept `cache`, which replaces the Run's cache setting for that call. A consumer that repeats a request on purpose, to confirm an answer, sends it with `cache=False`.

    `Run` accepts the named arguments `tool`, `model`, `project`, `agent_role`, `config_dir`, `general_log`, `timeout_secs`, `workers`, `base_url`, `sleep`, `keyring_lookup`, `tool_version`, `mode`, `cache`, `cancel` and `repository_root`. The injectable `base_url`, `sleep`, `keyring_lookup`, and `general_log` arguments allow tests to supply the corresponding effects.

    `Run.identity` returns the repository and project the Run records with each response, as a result value; it reads no key and also answers after the Run has ended. `sc_agent.decidr.check_answers` applies the rules for provider replies to answers from another source, such as a test fixture, and returns the typed answers or an error value.

    For the wheel's `log()` event, the caller may set `level`, `target`, and `fields`. The wheel sets `service`, `identity`, `version`, and `timestamp`; a caller-supplied value for one of those four fields is refused with an error value.

### Rationale

Owner ruling (2026-12-25), Rand Lee: "I would not expect public api changes unless they are discussed/cleared w/ consumers. I do expect @.atm-bd/hexide-bd-lite/roles/hexide-bd-architect.md principles to be followed through the entire stack from judge-jev/plan-anchor through the crates published by sc-agent".

Two consumers rebuilt the boundary and diverged, so the boundary moves into the wheel and integration code is generated from one template. A stored category and the send count replace message parsing and pinned id lists, and per-run limits and position-tagged results remove consumer workarounds.

### Consequences

**Positive:**

- Every Python consumer renders the same integration module and holds only its prompts and result handling.
- No consumer parses error text or pins id lists, and all Jev data takes one session-log path.

**Negative:**

- The wheel moves to maturin's mixed layout.

### Alternatives Considered

#### Alternative 1: A separate `server` category for 500, 503 and 504

**Description:** Count these final replies as `server` instead of `busy`.

**Why Rejected:** It extends the fixed set for a distinction no consumer acts on; `busy` already means "resubmit later".

#### Alternative 2: A "Consumer integration" recipe in the README

**Description:** Document the integration for each consumer to copy.

**Why Rejected:** Hand copies already diverged.

#### Alternative 3: An import-time version check in the consumer module

**Description:** Raise on import when the generated header's versions differ from the installed sc-agent or sitr.

**Why Rejected:** It hinders troubleshooting and development; mixed versions are documented as unsupported, not enforced.

### Implementation

The work lands on `rewrite/v1` and merges into `develop` in one PR; the tests are the acceptance criteria of REQ-SAG-0016, REQ-SAG-0017, REQ-SAG-0018, REQ-SAG-0702 and NFR-SAG-0003. Beyond the code: `CHANGELOG.md` (new) with "Breaking" and "Consumer migration" sections, the migration naming what judge-jev and plan-anchor delete (pinned id lists, `JEV.UNMAPPED`, message-text parsing, the `--timeout` refusal, the ignored `--max-workers`, the `provider="typesafe"` pin, result re-sorting, their retry loops and hand-written glue); the consumer template and `sc_agent/__init__.pyi`; `floors.toml`; and the sc-decidr wheel, with the decidr and sitr APIs, on PyPI as `sc-decidr`.
