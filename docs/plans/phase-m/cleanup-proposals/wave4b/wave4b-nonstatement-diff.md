# Wave 4b approved changes and record diffs

Panels 1–3 and owner-added panel 5 approved; panel 4 rejected. Non-statement edits require manual independent review.

## ADR-SAG-0004 — docs/adr/ADR-SAG-0004.md

Panel 2:

```json
{
  "record": "ADR-SAG-0004",
  "before": "The provider is chosen in one place, `sc-agent`.",
  "after": "The provider is chosen in one place, `sc-agent-config`.",
  "reword_justification": "The phase-m crate table replaces the removed sc-agent crate; the table assigns configuration to sc-agent-config. The choosing location needs architect confirmation."
}
```

Actual before → after diff (base 7c26ef71):

```diff
diff --git a/docs/adr/ADR-SAG-0004.md b/docs/adr/ADR-SAG-0004.md
index 1fd450cc..08d68605 100644
--- a/docs/adr/ADR-SAG-0004.md
+++ b/docs/adr/ADR-SAG-0004.md
@@ -56,7 +56,7 @@ A crate depends only on crates in lower layers. Inside layer 1 a crate depends o
 **Key Principles:**
 
 - A crate depends only on lower layers.
-- The provider is chosen in one place, `sc-agent`.
+- The provider is chosen in one place, `sc-agent-config`.
 
 ### Rationale
 
```

## REQ-SAG-0011 — docs/requirements/REQ-SAG-0011.md

Panel 5:

```json
{
  "record": "REQ-SAG-0011",
  "before": "Session storage MUST hold the row of every request that finished before the interrupt when `decidr` exits or the Python call returns.",
  "after": "Session storage MUST hold the row of every request that succeeded before the interrupt when `decidr` exits or the Python call returns."
}
```

Panel 5:

```json
{
  "record": "REQ-SAG-0011",
  "before": "CLI run: after SIGINT, and in a separate run after SIGTERM, during a batch, the session log holds a row for every request that finished before the signal.",
  "after": "CLI run: after SIGINT, and in a separate run after SIGTERM, during a batch, the session log holds a row for every request that succeeded before the signal."
}
```

Panel 5:

```json
{
  "record": "REQ-SAG-0011",
  "before": "Unit test: after `KeyboardInterrupt` during an `sc-agent-py` batch, the session log holds a row for every request that finished before the interrupt.",
  "after": "Unit test: after `KeyboardInterrupt` during an `sc-agent-py` batch, the session log holds a row for every request that succeeded before the interrupt."
}
```

Actual before → after diff (base 7c26ef71):

```diff
diff --git a/docs/requirements/REQ-SAG-0011.md b/docs/requirements/REQ-SAG-0011.md
index 7d6b9ad5..0beead6e 100644
--- a/docs/requirements/REQ-SAG-0011.md
+++ b/docs/requirements/REQ-SAG-0011.md
@@ -21,7 +21,7 @@ Definitions: `decidr` is the decision CLI, and `sc-agent-py` is the Python wheel
 - When `decidr` receives an interrupt, it MUST cancel the batch.
 - When a `KeyboardInterrupt` is raised in `sc-agent-py`, it MUST cancel the batch.
 - After an interrupt, every unfinished request MUST end with `decision.cancelled`.
-- Session storage MUST hold the row of every request that finished before the interrupt when `decidr` exits or the Python call returns.
+- Session storage MUST hold the row of every request that succeeded before the interrupt when `decidr` exits or the Python call returns.
 - A `KeyboardInterrupt` in `sc-agent-py` MUST be caught inside the Python call.
 - After a `KeyboardInterrupt`, the Python call MUST return one result per request of the batch.
 - `decidr` MUST exit non-zero after an interrupt.
@@ -37,10 +37,10 @@ An interrupted batch must leave a complete, readable session log and a clear fai
 - [ ] CLI run: sending SIGINT to `decidr` during a batch stops the in-flight requests.
 - [ ] CLI run: sending SIGTERM to `decidr` during a batch stops the in-flight requests.
 - [ ] CLI run: after SIGINT, and in a separate run after SIGTERM, during a batch, every unfinished request in the output ends with `decision.cancelled`.
-- [ ] CLI run: after SIGINT, and in a separate run after SIGTERM, during a batch, the session log holds a row for every request that finished before the signal.
+- [ ] CLI run: after SIGINT, and in a separate run after SIGTERM, during a batch, the session log holds a row for every request that succeeded before the signal.
 - [ ] Unit test: raising `KeyboardInterrupt` during an `sc-agent-py` batch stops the in-flight requests.
 - [ ] Unit test: raising `KeyboardInterrupt` during an `sc-agent-py` batch does not raise out of the call.
-- [ ] Unit test: after `KeyboardInterrupt` during an `sc-agent-py` batch, the session log holds a row for every request that finished before the interrupt.
+- [ ] Unit test: after `KeyboardInterrupt` during an `sc-agent-py` batch, the session log holds a row for every request that succeeded before the interrupt.
 - [ ] Unit test: after `KeyboardInterrupt` during an `sc-agent-py` batch, the call returns one result per request, each unfinished one a `decision.cancelled` error value.
 - [ ] CLI run: `decidr` exits non-zero after SIGINT, and in a separate run after SIGTERM, during a batch.
 
```

## REQ-SAG-0601 — docs/sc-agent-types/requirements/REQ-SAG-0601.md

Panel 1:

```json
{
  "record": "REQ-SAG-0601",
  "before": "After one worker receives a busy reply, a send from another worker to the same host through the same `HttpClient` does not start before the not-before time.",
  "after": "After one worker receives a busy reply, a send from another worker to the same provider endpoint does not start before the not-before time.",
  "reword_justification": "The approved holdoff scope is the provider endpoint rather than the host and HttpClient."
}
```

Panel 1:

```json
{
  "record": "REQ-SAG-0601",
  "before": "A send to a different host through the same `HttpClient` is not delayed by that not-before time.",
  "after": "A send to a different provider endpoint is not delayed by that not-before time.",
  "reword_justification": "The approved holdoff scope is the provider endpoint rather than the host and HttpClient."
}
```

Actual before → after diff (base 7c26ef71):

```diff
diff --git a/docs/sc-agent-types/requirements/REQ-SAG-0601.md b/docs/sc-agent-types/requirements/REQ-SAG-0601.md
index 08cab8d7..edeb40ff 100644
--- a/docs/sc-agent-types/requirements/REQ-SAG-0601.md
+++ b/docs/sc-agent-types/requirements/REQ-SAG-0601.md
@@ -51,8 +51,8 @@ Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.
 - [ ] Cancelling a held-off request ends its wait at once and returns a cancelled result.
 - [ ] A send that times out is resent unchanged and counts toward the maximum number of sends, and a request whose last attempt timed out ends with the timeout error.
 - [ ] A 402 response is returned after one send with the remote error id and message.
-- [ ] After one worker receives a busy reply, a send from another worker to the same host through the same `HttpClient` does not start before the not-before time.
-- [ ] A send to a different host through the same `HttpClient` is not delayed by that not-before time.
+- [ ] After one worker receives a busy reply, a send from another worker to the same provider endpoint does not start before the not-before time.
+- [ ] A send to a different provider endpoint is not delayed by that not-before time.
 
 ### Dependencies
 
```

## REQ-SAG-0701 — docs/sc-decision-runner/requirements/REQ-SAG-0701.md

Panel 3:

```json
{
  "record": "REQ-SAG-0701",
  "before": "A cache hit is a request whose successful result is served from an existing session row (REQ-SAG-0703).",
  "after": "A cache hit is a request whose successful result is served from an existing session row.",
  "reword_justification": "Remove only the reference to deleted REQ-SAG-0703."
}
```

Actual before → after diff (base 7c26ef71):

```diff
diff --git a/docs/sc-decision-runner/requirements/REQ-SAG-0701.md b/docs/sc-decision-runner/requirements/REQ-SAG-0701.md
index 5dbde8b8..9c6d3117 100644
--- a/docs/sc-decision-runner/requirements/REQ-SAG-0701.md
+++ b/docs/sc-decision-runner/requirements/REQ-SAG-0701.md
@@ -14,7 +14,7 @@
 
 ### Requirement Statement
 
-Definitions: A batch is the decision requests a caller passes in one call: one JSONL file, one stdin stream or one Python call. A worker sends one request at a time. A session ULID (Universally Unique Lexicographically Sortable Identifier) is the `session_id` of the session row that records a request's result. Results may be returned in any order. `send_batch` is the sc-agent function that takes a batch and returns one result per request. A session row is the record sc-agent stores for each answered request. A request's input position is its zero-based index in the batch. An error result is a result that carries the request's error in place of an answer. A cache hit is a request whose successful result is served from an existing session row (REQ-SAG-0703).
+Definitions: A batch is the decision requests a caller passes in one call: one JSONL file, one stdin stream or one Python call. A worker sends one request at a time. A session ULID (Universally Unique Lexicographically Sortable Identifier) is the `session_id` of the session row that records a request's result. Results may be returned in any order. `send_batch` is the sc-agent function that takes a batch and returns one result per request. A session row is the record sc-agent stores for each answered request. A request's input position is its zero-based index in the batch. An error result is a result that carries the request's error in place of an answer. A cache hit is a request whose successful result is served from an existing session row.
 
 **MUST statements:**
 
```

