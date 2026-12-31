//! The constants of the connection layer.

use std::time::Duration;

/// How many silence limits a body has before its rate is judged.
///
/// More than one, so that a body that stops is told from one that is slow.
pub(super) const RATE_GRACE_SILENCES: u32 = 2;

/// The wait after a connection that could not be accepted, so that a lasting failure does not spin.
pub(super) const ACCEPT_RETRY_DELAY: Duration = Duration::from_millis(100);
