//! The arguments of `run`.

use crate::cli::{FeatureArgs, LockArgs, SelectionArgs};

/// Arguments for the `run` subcommand.
#[derive(clap::Args)]
pub struct RunArgs {
    /// Build with the release profile.
    #[arg(long, env = "CCPM_RELEASE")]
    pub release: bool,
    /// The Switch host address to deploy to.
    #[arg(long, env = "CCPM_HOST")]
    pub host: Option<String>,
    /// The target to build; defaults to the manifest's default target.
    #[arg(long, env = "CCPM_TARGET")]
    pub target: Option<String>,
    /// The backend to build with; defaults to the target's first candidate.
    #[arg(long, env = "CCPM_BACKEND")]
    pub backend: Option<String>,
    /// The application to run.
    #[command(flatten)]
    pub selection: SelectionArgs,
    /// The features it is built with.
    #[command(flatten)]
    pub features: FeatureArgs,
    /// Whether the lockfile may change.
    #[command(flatten)]
    pub lock: LockArgs,
}
