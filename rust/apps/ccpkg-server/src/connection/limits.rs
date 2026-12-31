//! The limits the listener applies.

use std::time::Duration;

use crate::connection::drain_limits::DrainLimits;
use crate::connection::pace_limits::PaceLimits;

/// The bounds of the connections, `None` where the operator lifted one.
pub(super) struct Limits {
    /// Most connections served at once.
    pub max_connections: Option<usize>,
    /// Longest wait for the headers of a request.
    pub header_timeout: Option<Duration>,
    /// Largest request headers.
    pub max_header_bytes: Option<usize>,
    /// Most header fields of a request.
    pub max_headers: Option<usize>,
    /// The pace a request body is held to.
    pub pace: PaceLimits,
    /// Longest wait for a client to take part of an answer.
    pub write_timeout: Option<Duration>,
    /// What bounds the reading of a body nothing wants.
    pub drain: DrainLimits,
    /// Longest time a closing connection is still read.
    pub linger_time: Option<Duration>,
    /// Longest wait for the requests under way once asked to stop.
    pub stop_timeout: Duration,
}
