//! The arguments of `update`.

use crate::cli::LockArgs;

/// Arguments for the `update` subcommand.
#[derive(clap::Args)]
pub struct UpdateArgs {
    /// Whether the lockfile may change.
    #[command(flatten)]
    pub lock: LockArgs,
}
