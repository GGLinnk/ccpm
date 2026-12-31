//! The answer to a manual-refresh request.

use std::time::Duration;

/// The outcome of a manual-refresh request.
pub enum ManualOutcome {
    /// A refresh was scheduled.
    Scheduled,
    /// A refresh is already running.
    AlreadyRunning,
    /// The worker has stopped, so no refresh will run.
    WorkerStopped,
    /// The hourly cooldown has not elapsed yet.
    TooSoon {
        /// How long until a manual refresh is allowed again.
        retry_after: Duration,
    },
}
