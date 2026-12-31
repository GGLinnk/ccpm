//! The arguments of `build`.

use crate::cli::{FeatureArgs, LockArgs, SelectionArgs};

/// Arguments for the `build` subcommand.
#[derive(clap::Args)]
pub struct BuildArgs {
    /// Build with the release profile.
    #[arg(long, env = "CCPM_RELEASE")]
    pub release: bool,
    /// The target to build; defaults to the manifest's default target.
    #[arg(long, env = "CCPM_TARGET")]
    pub target: Option<String>,
    /// The backend to build with; defaults to the target's first candidate.
    #[arg(long, env = "CCPM_BACKEND")]
    pub backend: Option<String>,
    /// The packages to build.
    #[command(flatten)]
    pub selection: SelectionArgs,
    /// The features they are built with.
    #[command(flatten)]
    pub features: FeatureArgs,
    /// Whether the lockfile may change.
    #[command(flatten)]
    pub lock: LockArgs,
}
