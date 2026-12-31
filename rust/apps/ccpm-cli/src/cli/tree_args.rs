//! The arguments of `tree`.

use crate::cli::{FeatureArgs, SelectionArgs};

/// Arguments for the `tree` subcommand.
#[derive(clap::Args)]
pub struct TreeArgs {
    /// The packages whose dependencies are printed.
    #[command(flatten)]
    pub selection: SelectionArgs,
    /// The features whose dependencies are printed.
    #[command(flatten)]
    pub features: FeatureArgs,
}
