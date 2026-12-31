//! The arguments of `toolchain`.

use crate::cli::ToolchainCommand;

/// Arguments for the `toolchain` subcommand.
#[derive(clap::Args)]
pub struct ToolchainArgs {
    /// The toolchain operation to run.
    #[command(subcommand)]
    pub command: ToolchainCommand,
    /// The backend plugin that provides the toolchain; defaults to the
    /// enclosing project's default target's backend.
    #[arg(long, env = "CCPM_BACKEND")]
    pub backend: Option<String>,
}
