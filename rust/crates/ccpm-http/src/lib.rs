//! The HTTPS client of ccpm.
//!
//! One owner for the TLS provider, the user agent, and the size and time limits of every request.

mod byte_limit;
mod client;
mod defaults;
mod error;
mod time_limits;
mod tls;

pub use byte_limit::ByteLimit;
pub use client::HttpClient;
pub use defaults::{
    ARCHIVE_RESPONSE_LIMIT, CONNECT_TIME_LIMIT_SECONDS, DEFAULT_DECOMPRESSED_LIMIT,
    IDLE_TIME_LIMIT_SECONDS, INDEX_RESPONSE_LIMIT,
};
pub use error::HttpError;
pub use time_limits::TimeLimits;
pub use tls::{CpuFeature, FallbackReason, TlsSelection};
