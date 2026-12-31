//! The arguments of `init`.

use std::path::PathBuf;

/// Arguments for the `init` subcommand.
#[derive(clap::Args)]
pub struct InitArgs {
    /// The project directory; defaults to the current directory.
    #[arg(env = "CCPM_INIT_PATH", default_value = ".")]
    pub path: PathBuf,
}
