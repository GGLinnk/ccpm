//! The arguments of `publish`.

/// Arguments for the `publish` subcommand.
#[derive(clap::Args)]
pub struct PublishArgs {
    /// The registry to publish to; defaults to the configured registry.
    #[arg(long, env = "CCPM_REGISTRY")]
    pub registry: Option<String>,
}
