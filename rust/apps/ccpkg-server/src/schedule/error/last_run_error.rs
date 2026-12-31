//! Why the record of the last mirror refresh cannot be used.

use std::io;
use std::num::ParseIntError;

/// A record of the last mirror refresh that exists but says nothing.
#[derive(Debug, thiserror::Error)]
pub(crate) enum LastRunError {
    /// The record cannot be read.
    #[error("reading the record")]
    Read(#[source] io::Error),

    /// The record is not a count of seconds.
    #[error("the record is not a number of seconds")]
    NotSeconds(#[source] ParseIntError),

    /// The record counts more seconds than a point in time holds.
    #[error("{seconds} seconds is past the range of the clock")]
    OutOfRange {
        /// The recorded count.
        seconds: u64,
    },
}
