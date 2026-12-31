//! The settings of the commands that mirror devkitPro.

use ccpm_http::{
    ByteLimit, CONNECT_TIME_LIMIT_SECONDS, DEFAULT_DECOMPRESSED_LIMIT, IDLE_TIME_LIMIT_SECONDS,
    TimeLimits,
};

use crate::mirror::settings::MirrorSettings;

/// What bounds a mirror run.
#[derive(clap::Args)]
pub struct MirrorArgs {
    /// The largest size, in bytes, a mirrored repository database may decompress to.
    #[arg(
        long,
        env = "CCPKG_MAX_DECOMPRESSED_BYTES",
        default_value_t = DEFAULT_DECOMPRESSED_LIMIT.bytes(),
    )]
    max_decompressed_bytes: u64,
    /// Longest wait to connect to devkitPro, in seconds; 0 waits without limit.
    #[arg(
        long,
        env = "CCPKG_MIRROR_CONNECT_TIMEOUT",
        value_name = "SECONDS",
        default_value_t = CONNECT_TIME_LIMIT_SECONDS,
    )]
    mirror_connect_timeout: u64,
    /// Longest silence of devkitPro, in seconds; 0 waits without limit.
    #[arg(
        long,
        env = "CCPKG_MIRROR_IDLE_TIMEOUT",
        value_name = "SECONDS",
        default_value_t = IDLE_TIME_LIMIT_SECONDS,
    )]
    mirror_idle_timeout: u64,
}

impl MirrorArgs {
    /// The configured settings.
    pub fn settings(&self) -> MirrorSettings {
        MirrorSettings {
            decompressed_limit: ByteLimit::new(self.max_decompressed_bytes),
            time_limits: TimeLimits::from_secs(
                self.mirror_connect_timeout,
                self.mirror_idle_timeout,
            ),
        }
    }
}
