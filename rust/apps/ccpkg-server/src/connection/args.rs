//! The settings of the connections.

use std::num::NonZeroU64;
use std::time::Duration;

use ccpm_http::ByteLimit;

use crate::connection::constants::RATE_GRACE_SILENCES;
use crate::connection::defaults::{
    DEFAULT_BODY_TIMEOUT_SECONDS, DEFAULT_DRAIN_TIMEOUT_SECONDS, DEFAULT_HEADER_TIMEOUT_SECONDS,
    DEFAULT_LINGER_TIMEOUT_SECONDS, DEFAULT_MAX_CONNECTIONS, DEFAULT_MAX_HEADER_BYTES,
    DEFAULT_MAX_HEADERS, DEFAULT_MIN_BODY_RATE, DEFAULT_STOP_TIMEOUT_SECONDS,
    DEFAULT_WRITE_TIMEOUT_SECONDS, DRAIN_MARGIN_BYTES,
};
use crate::connection::drain_limits::DrainLimits;
use crate::connection::limits::Limits;
use crate::connection::pace_limits::PaceLimits;

/// What bounds the connections of the server.
#[derive(clap::Args)]
pub struct ConnectionArgs {
    /// Most connections served at once, further clients waiting; 0 lifts the limit.
    #[arg(long, env = "CCPKG_MAX_CONNECTIONS", default_value_t = DEFAULT_MAX_CONNECTIONS)]
    max_connections: usize,
    /// Longest wait for the headers of a request, an idle connection included, in seconds; 0 waits without limit.
    #[arg(
        long,
        env = "CCPKG_HEADER_TIMEOUT",
        value_name = "SECONDS",
        default_value_t = DEFAULT_HEADER_TIMEOUT_SECONDS,
    )]
    header_timeout: u64,
    /// Largest request headers accepted, in bytes; 0 leaves the bound of the HTTP library.
    #[arg(long, env = "CCPKG_MAX_HEADER_BYTES", default_value_t = DEFAULT_MAX_HEADER_BYTES)]
    max_header_bytes: usize,
    /// Most header fields a request may hold; 0 leaves the bound of the HTTP library.
    #[arg(long, env = "CCPKG_MAX_HEADERS", default_value_t = DEFAULT_MAX_HEADERS)]
    max_headers: usize,
    /// Longest silence of a client sending a body, in seconds; 0 waits without limit.
    #[arg(
        long,
        env = "CCPKG_BODY_TIMEOUT",
        value_name = "SECONDS",
        default_value_t = DEFAULT_BODY_TIMEOUT_SECONDS,
    )]
    body_timeout: u64,
    /// Slowest publish body accepted past its first moments, in bytes per second; 0 accepts any.
    #[arg(
        long,
        env = "CCPKG_MIN_BODY_RATE",
        value_name = "BYTES",
        default_value_t = DEFAULT_MIN_BODY_RATE,
    )]
    min_body_rate: u64,
    /// Longest wait for a client to take part of an answer, in seconds; 0 waits without limit.
    #[arg(
        long,
        env = "CCPKG_WRITE_TIMEOUT",
        value_name = "SECONDS",
        default_value_t = DEFAULT_WRITE_TIMEOUT_SECONDS,
    )]
    write_timeout: u64,
    /// Longest time spent reading away the body of an answered request, in seconds; 0 sets no limit.
    #[arg(
        long,
        env = "CCPKG_DRAIN_TIMEOUT",
        value_name = "SECONDS",
        default_value_t = DEFAULT_DRAIN_TIMEOUT_SECONDS,
    )]
    drain_timeout: u64,
    /// Most bytes read away from the body of an answered request; the publish limit and 1 MiB unless set.
    #[arg(long, env = "CCPKG_MAX_DRAINED_BYTES", value_name = "BYTES")]
    max_drained_bytes: Option<u64>,
    /// Longest time a closing connection is still read, in seconds; 0 closes at once.
    ///
    /// Reading it keeps the last answer from being reset away.
    #[arg(
        long,
        env = "CCPKG_LINGER_TIMEOUT",
        value_name = "SECONDS",
        default_value_t = DEFAULT_LINGER_TIMEOUT_SECONDS,
    )]
    linger_timeout: u64,
    /// Longest wait for the requests under way once asked to stop, in seconds.
    #[arg(
        long,
        env = "CCPKG_STOP_TIMEOUT",
        value_name = "SECONDS",
        default_value_t = DEFAULT_STOP_TIMEOUT_SECONDS,
    )]
    stop_timeout: u64,
}

impl ConnectionArgs {
    /// The configured limits of a server accepting publishes of `publish_limit`.
    pub(super) fn limits(&self, publish_limit: ByteLimit) -> Limits {
        let seconds = |count: u64| (count > 0).then(|| Duration::from_secs(count));
        let idle = seconds(self.body_timeout);
        Limits {
            max_connections: (self.max_connections > 0).then_some(self.max_connections),
            header_timeout: seconds(self.header_timeout),
            max_header_bytes: (self.max_header_bytes > 0).then_some(self.max_header_bytes),
            max_headers: (self.max_headers > 0).then_some(self.max_headers),
            pace: PaceLimits {
                idle,
                grace: idle
                    .unwrap_or(Duration::from_secs(DEFAULT_BODY_TIMEOUT_SECONDS))
                    .saturating_mul(RATE_GRACE_SILENCES),
                min_rate: NonZeroU64::new(self.min_body_rate),
            },
            write_timeout: seconds(self.write_timeout),
            drain: DrainLimits {
                bytes: self
                    .max_drained_bytes
                    .unwrap_or_else(|| publish_limit.bytes().saturating_add(DRAIN_MARGIN_BYTES)),
                time: seconds(self.drain_timeout),
                idle,
            },
            linger_time: seconds(self.linger_timeout),
            stop_timeout: Duration::from_secs(self.stop_timeout),
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    #[derive(Parser)]
    struct Command {
        #[command(flatten)]
        connections: ConnectionArgs,
    }

    fn limits(arguments: &[&str]) -> Limits {
        let arguments = ["ccpkg"].iter().chain(arguments);
        Command::parse_from(arguments)
            .connections
            .limits(ByteLimit::new(100))
    }

    #[test]
    fn drains_a_publish_just_over_the_limit_unless_told_otherwise() {
        assert_eq!(limits(&[]).drain.bytes, 100 + DRAIN_MARGIN_BYTES);
        assert_eq!(limits(&["--max-drained-bytes", "7"]).drain.bytes, 7);
    }

    #[test]
    fn a_silent_body_is_due_before_its_rate_is_judged() {
        let limits = limits(&["--body-timeout", "3"]);

        assert!(limits.pace.grace > limits.pace.idle.unwrap());
    }

    #[test]
    fn zero_lifts_a_limit() {
        let lifted = limits(&[
            "--max-connections=0",
            "--header-timeout=0",
            "--max-header-bytes=0",
            "--max-headers=0",
            "--body-timeout=0",
            "--min-body-rate=0",
            "--write-timeout=0",
            "--drain-timeout=0",
            "--linger-timeout=0",
        ]);

        assert_eq!(lifted.max_connections, None);
        assert_eq!(lifted.header_timeout, None);
        assert_eq!(lifted.max_header_bytes, None);
        assert_eq!(lifted.max_headers, None);
        assert_eq!(lifted.pace.idle, None);
        assert_eq!(lifted.pace.min_rate, None);
        assert_eq!(lifted.write_timeout, None);
        assert_eq!(lifted.drain.time, None);
        assert_eq!(lifted.linger_time, None);
    }
}
