//! The limits of a connection unless configured otherwise.

/// Most connections served at once.
pub(super) const DEFAULT_MAX_CONNECTIONS: usize = 256;

/// Longest wait for request headers, in seconds, an idle connection included.
///
/// Above the 60 seconds a common reverse proxy keeps an idle connection for.
pub(super) const DEFAULT_HEADER_TIMEOUT_SECONDS: u64 = 75;

/// Largest request headers accepted, in bytes.
pub(super) const DEFAULT_MAX_HEADER_BYTES: usize = 64 * 1024;

/// Most header fields a request may hold.
pub(super) const DEFAULT_MAX_HEADERS: usize = 100;

/// Longest silence of a client sending a body, in seconds.
pub(super) const DEFAULT_BODY_TIMEOUT_SECONDS: u64 = 30;

/// Slowest body accepted, in bytes per second: the default publish limit takes under ten hours.
pub(super) const DEFAULT_MIN_BODY_RATE: u64 = 4096;

/// Longest wait for a client to take part of an answer, in seconds.
pub(super) const DEFAULT_WRITE_TIMEOUT_SECONDS: u64 = 60;

/// Longest time spent reading away the body of an answered request, in seconds.
pub(super) const DEFAULT_DRAIN_TIMEOUT_SECONDS: u64 = 60;

/// Bytes read away past the publish limit, so that a publish just over it gets its refusal.
pub(super) const DRAIN_MARGIN_BYTES: u64 = 1024 * 1024;

/// Longest time a connection is still read while it closes, in seconds.
pub(super) const DEFAULT_LINGER_TIMEOUT_SECONDS: u64 = 5;

/// Longest wait for the requests under way once asked to stop, in seconds.
///
/// A container host kills what it asked to stop a few seconds later.
pub(super) const DEFAULT_STOP_TIMEOUT_SECONDS: u64 = 2;
