//! The cadence of the mirror refreshes.

use std::time::Duration;

/// The file of the data directory recording the last complete refresh.
pub(super) const LAST_RUN_FILE: &str = "mirror-last-run";

/// Automatic mirror refresh cadence: once a week.
pub(super) const AUTO_REFRESH_INTERVAL: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// Minimum spacing between accepted manual refreshes: once an hour.
pub(super) const MANUAL_REFRESH_COOLDOWN: Duration = Duration::from_secs(60 * 60);

/// Shortest wait after a failed refresh, so that a lasting upstream failure cannot busy-loop.
pub(super) const RETRY_BACKOFF: Duration = Duration::from_secs(60 * 60);
