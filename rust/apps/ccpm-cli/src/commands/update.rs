//! The `update` subcommand.

use anyhow::{Context, Result};
use ccpm_logging::LogSettings;
use ccpm_manifest::Lockfile;
use ccpm_workspace::Selection;

use crate::context;

/// Re-resolve the dependency graph of the whole project and rewrite `ccpm.lock`.
pub fn run(log: &LogSettings) -> Result<()> {
    let cwd = std::env::current_dir().context("determining the current directory")?;
    let project = context::discover_project(&cwd)?;
    let every_member = Selection {
        workspace: true,
        ..Selection::default()
    };
    let connected = context::connect(&project, &every_member, None, None, log)?;

    let mut resolved: Vec<Lockfile> = Vec::with_capacity(connected.len());
    for built in &connected {
        let target = context::require_toolchain(&built.plugin, &built.group.target)?.target;
        resolved.push(
            ccpm_build::resolve_project(&project, &target, &built.plugin)
                .context("resolving dependencies")?,
        );
    }
    let lockfile = ccpm_build::merge_lockfiles(resolved);
    ccpm_build::write_lockfile(&project, &lockfile)
        .with_context(|| format!("writing the lockfile of {}", project.root().display()))?;
    println!("Updated ccpm.lock ({} package(s))", lockfile.packages.len());
    Ok(())
}
