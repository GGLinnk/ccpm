//! The `build` subcommand.

use anyhow::{Context, Result};
use ccpm_core::Profile;
use ccpm_logging::LogSettings;

use crate::cli::BuildArgs;
use crate::context::{self, ProjectEnv};

/// Build the application in the current project.
pub fn run(args: &BuildArgs, log: &LogSettings) -> Result<()> {
    let cwd = std::env::current_dir().context("determining the current directory")?;
    let env = ProjectEnv::load(&cwd, args.target.as_deref(), args.backend.as_deref(), log)?;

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
