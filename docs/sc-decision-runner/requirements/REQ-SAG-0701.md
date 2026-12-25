# Requirement: Batches of decision requests run in parallel

**Status:** Approved  
**Version:** 0.4.1  
**Created:** 2026-11-09  
**Last Updated:** 2026-12-25  
**Owner:** Rand Lee  

---

## REQ-SAG-0701: Batches of decision requests run in parallel

**Status:** Approved  

### Requirement Statement

Definitions: A batch is the decision requests a caller passes in one call: one JSONL file, one stdin stream or one Python call. In a Python call, an item that is not a JSON object is not a decision request, and the call returns one error and sends nothing. A worker sends one request at a time. A session ULID (Universally Unique Lexicographically Sortable Identifier) is the id sc-agent gives a request when it sends it. A successful request's session row is stored under that id as its `session_id`. A failed request has the id and no session row, and a cache hit has the `session_id` of the existing row. Results may be returned in any order. `send_batch` is the sc-agent function that takes a batch and returns one result per request. A session row is the record sc-agent stores for each answered request. A request's input position is its zero-based index in the batch. An error result is a result that carries the request's error in place of an answer. A cache hit is a request whose successful result is served from an existing session row.

**MUST statements:**

- `sc-agent`'s `send_batch` MUST run the requests of one batch in parallel across workers.
- The number of workers MUST be the `workers` setting.
- When `workers` is not set, the number of workers MUST be 8.
- Each result MUST carry the session ULID of the request it answers.
- Each result MUST carry the input position of the request it answers.
- A failed request MUST be returned as that request's error result.
- When one request fails, the other requests of the batch MUST still run.
- Cancelling the batch MUST stop every request that has not finished.

### Rationale

Tasks send tens of thousands of decisions, and one slow or failed request must not hold up or stop the others.

Owner ruling (2026-11-20), Rand Lee: "I do not require results in request order."

Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.

### Success Criteria

**Acceptance Criteria:**

- [ ] With the default of 8 workers, a batch of 40 requests sent to a test server that holds every reply until 8 requests are in flight completes, and the server never sees more than 8 requests in flight.
- [ ] Unit test: with the number of workers set to 1 in configuration, the test server never sees more than one request in flight from the same batch.
- [ ] In a batch of 3 requests, each result carries the input position (0, 1 or 2) of the request it answers.
- [ ] A batch in which one request fails returns that error tagged with its session ULID and returns every other result.
- [ ] Cancelling a running batch returns cancelled results for every unfinished request.
- [ ] A batch request that is a cache hit returns the `session_id` of the row that already holds its result.

### Dependencies

**Related:**

- ADR-SAG-0001
- REQ-SAG-0601
