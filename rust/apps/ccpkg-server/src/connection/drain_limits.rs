//! What bounds the reading of a body nothing wants.

use std::time::Duration;

/// The bounds of a drain.
#[derive(Debug, Clone, Copy)]
pub(super) struct DrainLimits {
    /// Most bytes read.
    pub bytes: u64,
    /// Longest time in all.
    pub time: Option<Duration>,
    /// Longest silence between two pieces.
    pub idle: Option<Duration>,
}
