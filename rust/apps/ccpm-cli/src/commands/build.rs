//! The `build` subcommand.

use anyhow::{Context, Result};
use ccpm_core::Profile;

use crate::cli::BuildArgs;
use crate::context::{self, ProjectEnv};

/// Build the application in the current project.
pub fn run(args: &BuildArgs) -> Result<()> {
    let cwd = std::env::current_dir().context("determining the current directory")?;
    let env = ProjectEnv::load(&cwd, args.target.as_deref(), args.backend.as_deref())?;

    let profile = if args.release {
        Profile::Release
    } else {
        Profile::Dev
    };

    let report = context::run_build(&env, profile)?;
    println!(
        "Built {} ({} compiled, {} up to date)",
        report.artifact.display(),
        report.compiled,
        report.up_to_date,
    );
    Ok(())
}
