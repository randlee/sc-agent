# Requirement: Interrupt cancels cleanly

**Status:** Approved  
**Version:** 0.5.2  
**Created:** 2026-11-09  
**Last Updated:** 2026-12-25  
**Owner:** Rand Lee  

---

## REQ-SAG-0011: Interrupt cancels cleanly

**Status:** Approved  

### Requirement Statement

Definitions: `decidr` is the decision CLI, and `sc-agent-py` is the crate that builds the sc-decidr Python wheel, which holds the decidr API. An interrupt is Ctrl-C, SIGINT or SIGTERM delivered to `decidr`, or a `KeyboardInterrupt` raised in Python while `sc-agent-py` is running. The session log is the session rows in the computer's session database, one for each request that succeeded (REQ-SAG-0005). A batch is the set of requests sent by one `decidr` command or one `sc-agent-py` call. The Python call is the `sc-agent-py` call that sent the batch. An unfinished request is a request of the batch that has no result when the interrupt arrives. `decision.cancelled` is the error id given to a cancelled request.

**MUST statements:**

- When `decidr` receives an interrupt, it MUST cancel the batch.
- When a `KeyboardInterrupt` is raised in `sc-agent-py`, it MUST cancel the batch.
- After an interrupt, every unfinished request MUST end with `decision.cancelled`.
- Session storage MUST hold the row of every request that succeeded before the interrupt when `decidr` exits or the Python call returns.
- A `KeyboardInterrupt` in `sc-agent-py` MUST be caught inside the Python call.
- After a `KeyboardInterrupt`, the Python call MUST return one result per request of the batch.
- `decidr` MUST exit non-zero after an interrupt.

### Rationale

An interrupted batch must leave a complete, readable session log and a clear failure status instead of lost rows and a silent exit.

### Success Criteria

**Acceptance Criteria:**

- [ ] CLI run: sending SIGINT to `decidr` during a batch stops the in-flight requests.
- [ ] CLI run: sending SIGTERM to `decidr` during a batch stops the in-flight requests.
- [ ] CLI run: after SIGINT, and in a separate run after SIGTERM, during a batch, every unfinished request in the output ends with `decision.cancelled`.
- [ ] CLI run: after SIGINT, and in a separate run after SIGTERM, during a batch, the session log holds a row for every request that succeeded before the signal.
- [ ] Unit test: raising `KeyboardInterrupt` during an `sc-agent-py` batch stops the in-flight requests.
- [ ] Unit test: raising `KeyboardInterrupt` during an `sc-agent-py` batch does not raise out of the call.
- [ ] Unit test: after `KeyboardInterrupt` during an `sc-agent-py` batch, the session log holds a row for every request that succeeded before the interrupt.
- [ ] Unit test: after `KeyboardInterrupt` during an `sc-agent-py` batch, the call returns one result per request, each unfinished one a `decision.cancelled` error value.
- [ ] CLI run: `decidr` exits non-zero after SIGINT, and in a separate run after SIGTERM, during a batch.

### Dependencies

**Related:**

- REQ-SAG-0701
- REQ-SAG-0005
