//! Why data could not be decompressed.

use ccpm_http::ByteLimit;
use ruzstd::decoding::errors::FrameDecoderError;

/// Data that could not be decompressed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum DecompressError {
    /// The data starts as neither zstd, xz nor gzip.
    #[error("unrecognized compression, zstd, xz or gzip expected")]
    UnrecognizedCompression,

    /// The header of a zstd frame is invalid.
    #[error("the zstd frame header is invalid")]
    ZstdFrame(#[source] FrameDecoderError),

    /// The compressed stream is corrupt or cut short.
    #[error("the compressed stream is corrupt")]
    Corrupt(#[source] std::io::Error),

    /// The decompressed data is larger than allowed.
    #[error("the decompressed data exceeds the limit of {limit}")]
    TooLarge {
        /// The limit that was in force.
        limit: ByteLimit,
    },
}
