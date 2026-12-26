# Requirement: Cancellation of caller sleep callbacks

**Status:** Approved  
**Version:** 1.0.1  
**Created:** 2026-12-01  
**Last Updated:** 2026-12-25  
**Owner:** Rand Lee  

---

## REQ-SAG-0711: Cancellation of caller sleep callbacks

**Status:** Approved  

### Requirement Statement

Definitions: The wheel is the sc-decidr Python wheel (REQ-SAG-0018). A run is a context for model requests. A sleep callback is a caller-provided function the wheel invokes to wait during a run. A run is cancelled when its cancellation signal is set. The wait is the operation that invokes the sleep callback. A cancelled result is the error value with id `decision.cancelled`.

**MUST statements:**

- When cancellation occurs while a sleep callback is running, the wait MUST return a cancelled result after the sleep callback returns.

**MUST NOT statements:**

- The wheel MUST NOT call a sleep callback when the run is already cancelled.

### Rationale

A caller-provided callback runs its own code to completion; the wheel observes cancellation when that callback returns.

### Success Criteria

**Acceptance Criteria:**

- [ ] A test cancels a run inside its sleep callback and checks that the callback finishes and the wait returns `decision.cancelled`.
- [ ] A test cancels a run before the wait and checks that the sleep callback is not called.