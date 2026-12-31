//! The `run` subcommand.

use anyhow::{Context, Result, bail};
use ccpm_backend::DebugBackend;
use ccpm_core::Profile;
use ccpm_logging::LogSettings;
use ccpm_manifest::PackageKind;

use crate::cli::RunArgs;
use crate::context::{self, PluginGroup};

/// Build the selected application and deploy it to a Switch.
pub fn run(args: &RunArgs, log: &LogSettings) -> Result<()> {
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
    // Refused before anything is built, when there is not exactly one to run.
    let (name, built_by) = only_application(&connected)?;

    let profile = if args.release {
        Profile::Release
    } else {
        Profile::Dev
    };

    let report = context::run_build(&project, &connected, profile, args.lock.write(), &features)?;
    let artifact = report
        .packages
        .iter()
        .find(|built| built.name == name)
        .map(|built| &built.artifact)
        .with_context(|| format!("the build made no artifact of {name}"))?;
    println!("Deploying {}", artifact.display());
    built_by
        .plugin
        .deploy(artifact, args.host.as_deref())
        .context("deploying to the Switch")?;
    println!("Deployed {}", artifact.display());
    Ok(())
}

/// The one application selected, and the group that builds it.
fn only_application<'c, 'p>(
    connected: &'c [PluginGroup<'p>],
) -> Result<(&'p str, &'c PluginGroup<'p>)> {
    let applications: Vec<(&str, &PluginGroup<'_>)> = connected
        .iter()
        .flat_map(|built| {
            built
                .group
                .packages
                .iter()
                .filter(|package| package.package().kind == PackageKind::App)
                .map(move |package| (package.name(), built))
        })
        .collect();
    match applications.as_slice() {
        [application] => Ok(*application),
        [] => bail!("no application is selected to run"),
        several => bail!(
            "several applications are selected: {}; choose one with --package",
            several
                .iter()
                .map(|(name, _)| *name)
                .collect::<Vec<_>>()
                .join(", "),
        ),
    }
}
