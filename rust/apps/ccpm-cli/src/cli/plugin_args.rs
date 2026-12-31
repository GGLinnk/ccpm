//! The arguments of `plugin`.

use crate::cli::PluginCommand;

/// Arguments for the `plugin` subcommand.
#[derive(clap::Args)]
pub struct PluginArgs {
    /// The plugin operation to run.
    #[command(subcommand)]
    pub command: PluginCommand,
}
