//! The deadline of the next piece of a request body.

use std::time::Duration;

use tokio::time::Instant;

use crate::connection::error::BodyError;
use crate::connection::pace_limits::PaceLimits;

/// How far one body is, against the pace it must keep.
pub(super) struct Pace {
    limits: PaceLimits,
    started: Instant,
    received: u64,
}

impl Pace {
    /// The pace of a body asked for now.
    pub fn start(limits: PaceLimits) -> Self {
        Pace {
            limits,
            started: Instant::now(),
            received: 0,
        }
    }

    /// Count the bytes of a piece that arrived.
    pub fn count(&mut self, bytes: usize) {
        self.received = self.received.saturating_add(bytes as u64);
    }

    /// When the next piece is due, and the failure of a body that is late.
    ///
    /// The silence limit and the minimum rate each set a deadline, the earlier one binding.
    pub fn deadline(&self) -> Option<(Instant, BodyError)> {
        let silence = self.limits.idle.map(|idle| Instant::now() + idle);
        let rate = self.limits.min_rate.map(|rate| {
            let earned = Duration::from_secs(self.received / rate);
            self.started + self.limits.grace + earned
        });
        match (silence, rate) {
            (Some(silence), Some(rate)) if rate < silence => Some((rate, BodyError::TooSlow)),
            (Some(silence), _) => Some((silence, BodyError::Stalled)),
            (None, Some(rate)) => Some((rate, BodyError::TooSlow)),
            (None, None) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU64;

    use super::*;

    const GRACE: Duration = Duration::from_secs(10);

    fn pace(idle: Option<u64>, rate: u64) -> Pace {
        Pace::start(PaceLimits {
            idle: idle.map(Duration::from_secs),
            grace: GRACE,
            min_rate: NonZeroU64::new(rate),
        })
    }

    #[test]
    fn a_silence_is_due_before_the_rate_of_a_fresh_body() {
        let (_, late) = pace(Some(5), 100).deadline().unwrap();

        assert!(matches!(late, BodyError::Stalled));
    }

    #[test]
    fn each_byte_received_puts_the_rate_deadline_off() {
        let mut body = pace(None, 100);
        let (first, late) = body.deadline().unwrap();
        body.count(1000);
        let (second, _) = body.deadline().unwrap();

        assert!(matches!(late, BodyError::TooSlow));
        assert_eq!(first - body.started, GRACE);
        assert_eq!(second - first, Duration::from_secs(10));
    }

    #[test]
    fn a_body_that_trickles_is_too_slow_within_its_silence_limit() {
        let mut body = pace(Some(30), 1_000_000);
        body.count(1);

        let (_, late) = body.deadline().unwrap();

        assert!(matches!(late, BodyError::TooSlow));
    }

    #[test]
    fn lifted_limits_set_no_deadline() {
        assert!(pace(None, 0).deadline().is_none());
    }
}
