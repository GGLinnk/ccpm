//! The `update` subcommand.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use anyhow::{Context, Result, bail};
use ccpm_build::{LockRequest, LockTarget, LockedVersions};
use ccpm_core::{BackendKind, Target};
use ccpm_logging::LogSettings;
use ccpm_plugin::ProcessBackend;
use ccpm_workspace::Project;

use crate::cli::UpdateArgs;
use crate::context;

/// Move the locked versions of the whole project to what their sources offer.
///
/// Every candidate backend of every target of every member is resolved.
pub fn run(args: &UpdateArgs, log: &LogSettings) -> Result<()> {
    let cwd = std::env::current_dir().context("determining the current directory")?;
    let project = context::discover_project(&cwd)?;
    let connected = connect_declared(&project, log)?;
    let targets: Vec<LockTarget<'_>> = connected
        .iter()
        .map(|(target, plugin)| LockTarget {
            target: target.clone(),
            packages: plugin,
            needed: None,
        })
        .collect();
    let outcome = ccpm_build::lock_project(&LockRequest {
        project: &project,
        targets: &targets,
        versions: LockedVersions::Move,
        write: args.lock.write(),
    })
    .map_err(context::advised_on_lock)
    .with_context(|| format!("updating the lockfile of {}", project.root().display()))?;

    let packages = outcome.lockfile.packages.len();
    if outcome.written {
        println!("Updated ccpm.lock ({packages} package(s))");
    } else {
        println!("ccpm.lock is up to date ({packages} package(s))");
    }
    Ok(())
}

/// Start the plugin of every build the project declares, each with its target.
///
/// A build no plugin can resolve is reported and left out, so its locked entries are kept.
/// It fails only when none can be resolved.
fn connect_declared(project: &Project, log: &LogSettings) -> Result<Vec<(Target, ProcessBackend)>> {
    let declared = project.declared_builds();
    if declared.is_empty() {
        bail!("no package of the project declares a target in `[targets]`, nothing to resolve");
    }

    let mut plugins: BTreeMap<BackendKind, Option<ProcessBackend>> = BTreeMap::new();
    let mut connected = Vec::with_capacity(declared.len());
    let mut unresolved: Vec<anyhow::Error> = Vec::new();
    for (target, backend) in declared {
        let plugin = match plugins.entry(backend) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let started = context::resolve_plugin(entry.key(), log)
                    .map_err(|error| unresolved.push(error))
                    .ok();
                entry.insert(started)
            }
        };
        let Some(plugin) = plugin else {
            continue;
        };
        match plugin.require_target(&target) {
            Ok(()) => connected.push((target, plugin.clone())),
            Err(error) => unresolved.push(error.into()),
        }
    }

    let mut unresolved = unresolved.into_iter();
    if connected.is_empty()
        && let Some(first) = unresolved.next()
    {
        return Err(first);
    }
    for error in unresolved {
        eprintln!("warning: not updated, its locked entries are kept: {error:#}");
    }
    Ok(connected)
}
