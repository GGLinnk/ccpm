//! The decompression setting of the commands that mirror devkitPro.

use ccpm_http::{ByteLimit, DEFAULT_DECOMPRESSED_LIMIT};

/// What bounds the data the mirror decompresses.
#[derive(clap::Args)]
pub(crate) struct DecompressionArgs {
    /// The largest size, in bytes, a mirrored repository database may decompress to.
    #[arg(
        long,
        env = "CCPKG_MAX_DECOMPRESSED_BYTES",
        default_value_t = DEFAULT_DECOMPRESSED_LIMIT.bytes(),
    )]
    max_decompressed_bytes: u64,
}

impl DecompressionArgs {
    /// The configured limit.
    pub(crate) fn limit(&self) -> ByteLimit {
        ByteLimit::new(self.max_decompressed_bytes)
    }
}
