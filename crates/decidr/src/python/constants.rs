use std::time::Duration;

/// Poll interval of the Python signal check while a native call runs.
pub const SIGNAL_POLL: Duration = Duration::from_millis(20);

/// The mode a run records when the caller names none (ADR-SAG-0023).
pub const RUN_MODE: &str = "run";
