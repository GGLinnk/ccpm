//! The arguments of `publish`.

use ccpm_http::{CONNECT_TIME_LIMIT_SECONDS, IDLE_TIME_LIMIT_SECONDS};

/// Arguments for the `publish` subcommand.
#[derive(clap::Args)]
pub struct PublishArgs {
    /// The registry to publish to; defaults to the configured registry.
    #[arg(long, env = "CCPM_REGISTRY")]
    pub registry: Option<String>,
    /// Longest wait to connect to the registry, in seconds; 0 waits without limit.
    #[arg(
        long,
        env = "CCPM_CONNECT_TIMEOUT",
        value_name = "SECONDS",
        default_value_t = CONNECT_TIME_LIMIT_SECONDS
    )]
    pub connect_timeout: u64,
    /// Longest silence of the registry, in seconds; 0 waits without limit.
    #[arg(
        long,
        env = "CCPM_IDLE_TIMEOUT",
        value_name = "SECONDS",
        default_value_t = IDLE_TIME_LIMIT_SECONDS
    )]
    pub idle_timeout: u64,
}
