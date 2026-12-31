//! The `build` subcommand.

use anyhow::{Context, Result};
use ccpm_build::BuildReport;
use ccpm_core::Profile;
use ccpm_logging::LogSettings;

use crate::cli::BuildArgs;
use crate::context;

/// Build the selected packages of the current project.
pub fn run(args: &BuildArgs, log: &LogSettings) -> Result<()> {
    // Read before any plugin starts, so a value that reads as no feature fails at once.
    let features = args.features.request()?;
    let cwd = std::env::current_dir().context("determining the current directory")?;
    let project = context::discover_project(&cwd)?;
    let connected = context::connect(
        &project,
        &args.selection.selection(),
        args.target.as_deref(),
        args.backend.as_deref(),
        log,
    )?;

    let profile = if args.release {
        Profile::Release
    } else {
        Profile::Dev
    };

    let report = context::run_build(&project, &connected, profile, args.lock.write(), &features)?;
    print_report(&report);
    Ok(())
}

/// Say what a build made, and how much it compiled.
fn print_report(report: &BuildReport) {
    let counts = format!(
        "({} compiled, {} up to date)",
        report.compiled, report.up_to_date,
    );
    match report.packages.as_slice() {
        [] => println!("Nothing to build {counts}"),
        [built] => println!("Built {} {counts}", built.artifact.display()),
        packages => {
            for built in packages {
                println!("Built {}", built.artifact.display());
            }
            println!("Built {} packages {counts}", packages.len());
        }
    }
}
