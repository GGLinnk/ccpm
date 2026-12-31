//! The operations of `toolchain`.

use clap::Subcommand;

/// The `toolchain` operations.
#[derive(Subcommand)]
pub enum ToolchainCommand {
    /// Report whether the backend's toolchain is installed.
    Status,
    /// Install a console's toolchain through the backend plugin.
    Install {
        /// The target console whose toolchain to install.
        #[arg(long, env = "CCPM_TARGET", default_value = "switch")]
        target: String,
    },
}
