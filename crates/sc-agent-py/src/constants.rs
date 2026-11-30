use std::time::Duration;

/// How long a Database call waits for the store's lock before it fails.
pub const LOCK_WAIT: Duration = Duration::from_secs(10);
/// Cancellation-check interval while waiting for the store's lock.
pub const LOCK_POLL: Duration = Duration::from_millis(50);
/// Poll interval of the Python signal check while a native call runs.
pub const SIGNAL_POLL: Duration = Duration::from_millis(20);

/// The mode a run records when the caller names none (ADR-SAG-0023).
pub const RUN_MODE: &str = "run";
