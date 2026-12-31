//! The `run` subcommand.

use anyhow::{Context, Result};
use ccpm_backend::DebugBackend;
use ccpm_core::Profile;

use crate::cli::RunArgs;
use crate::context::{self, ProjectEnv};

/// Build the application and deploy it to a Switch.
pub fn run(args: &RunArgs) -> Result<()> {
    let cwd = std::env::current_dir().context("determining the current directory")?;
    let env = ProjectEnv::load(&cwd, args.target.as_deref(), args.backend.as_deref())?;

    let profile = if args.release {
        Profile::Release
    } else {
        Profile::Dev
    };

    let report = context::run_build(&env, profile)?;
    println!("Deploying {}", report.artifact.display());
    env.plugin
        .deploy(&report.artifact, args.host.as_deref())
        .context("deploying to the Switch")?;
    println!("Deployed {}", report.artifact.display());
    Ok(())
}
