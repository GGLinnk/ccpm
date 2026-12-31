//! The HTTPS client of ccpm.
//!
//! One owner for the TLS provider, the user agent and the size limits of every download.

mod byte_limit;
mod client;
mod defaults;
mod error;
mod tls;

pub use byte_limit::ByteLimit;
pub use client::HttpClient;
pub use defaults::{ARCHIVE_RESPONSE_LIMIT, DEFAULT_DECOMPRESSED_LIMIT, INDEX_RESPONSE_LIMIT};
pub use error::HttpError;
pub use tls::{CpuFeature, FallbackReason, TlsSelection};
