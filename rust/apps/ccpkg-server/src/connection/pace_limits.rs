//! What bounds the arrival of a request body.

use std::num::NonZeroU64;
use std::time::Duration;

/// The pace a request body must keep.
#[derive(Debug, Clone, Copy)]
pub(super) struct PaceLimits {
    /// Longest silence between two pieces.
    pub idle: Option<Duration>,
    /// Time a body has before its rate is judged.
    pub grace: Duration,
    /// Slowest rate, in bytes per second.
    pub min_rate: Option<NonZeroU64>,
}
