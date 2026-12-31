//! The operations of `plugin`.

use std::path::PathBuf;

use clap::Subcommand;

/// The `plugin` operations.
#[derive(Subcommand)]
pub enum PluginCommand {
    /// List the installed plugins.
    List,
    /// Install a plugin into the store from a directory.
    Add {
        /// The plugin directory to install.
        #[arg(env = "CCPM_PLUGIN_PATH")]
        path: PathBuf,
    },
    /// Register a locally built plugin directory in place.
    Link {
        /// The plugin directory to register.
        #[arg(env = "CCPM_PLUGIN_PATH")]
        path: PathBuf,
    },
    /// Remove an installed or linked plugin.
    Remove {
        /// The name of the plugin to remove.
        #[arg(env = "CCPM_PLUGIN_NAME")]
        name: String,
    },
}
