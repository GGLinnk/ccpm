//! How long a request waits for a server.

use std::time::Duration;

use crate::defaults::{CONNECT_TIME_LIMIT_SECONDS, IDLE_TIME_LIMIT_SECONDS};

/// The longest a server may take to be reached, or stay silent.
///
/// Neither bounds a whole transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeLimits {
    /// Longest name resolution, and longest connection setup with its TLS handshake.
    pub connect: Option<Duration>,
    /// Longest wait for one read from, or write to, a connection.
    pub idle: Option<Duration>,
}

impl TimeLimits {
    /// The limits of `connect` and `idle` seconds, zero seconds lifting a limit.
    pub fn from_secs(connect: u64, idle: u64) -> Self {
        let limit = |seconds| (seconds > 0).then(|| Duration::from_secs(seconds));
        TimeLimits {
            connect: limit(connect),
            idle: limit(idle),
        }
    }
}

impl Default for TimeLimits {
    fn default() -> Self {
        Self::from_secs(CONNECT_TIME_LIMIT_SECONDS, IDLE_TIME_LIMIT_SECONDS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_seconds_lift_a_limit() {
        assert_eq!(
            TimeLimits::from_secs(0, 3),
            TimeLimits {
                connect: None,
                idle: Some(Duration::from_secs(3)),
            },
        );
    }

    #[test]
    fn bounds_a_connection_and_a_silence_unless_told_otherwise() {
        let limits = TimeLimits::default();

        assert!(limits.connect.is_some() && limits.idle.is_some());
    }
}
