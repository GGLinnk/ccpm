//! What bounds one mirror run.

use ccpm_http::{ByteLimit, TimeLimits};

/// The bounds of a mirror run.
#[derive(Debug, Clone, Copy)]
pub struct MirrorSettings {
    /// The largest size a repository database may decompress to.
    pub decompressed_limit: ByteLimit,
    /// How long a request waits for devkitPro.
    pub time_limits: TimeLimits,
}
