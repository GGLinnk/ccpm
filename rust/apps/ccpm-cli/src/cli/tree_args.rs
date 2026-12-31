//! The arguments of `tree`.

use crate::cli::SelectionArgs;

/// Arguments for the `tree` subcommand.
#[derive(clap::Args)]
pub struct TreeArgs {
    /// The packages whose dependencies are printed.
    #[command(flatten)]
    pub selection: SelectionArgs,
}
