//! The `tree` subcommand.

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use ccpm_build::feature_roots;
use ccpm_logging::LogSettings;
use ccpm_manifest::{LockedPackage, LockedSource};
use ccpm_resolver::{activate, check_request};
use ccpm_workspace::LoadedPackage;

use crate::cli::TreeArgs;
use crate::context;

/// Print the resolved dependency tree of each selected package.
pub fn run(args: &TreeArgs, log: &LogSettings) -> Result<()> {
    let features = args.features.request()?;
    let cwd = std::env::current_dir().context("determining the current directory")?;
    let project = context::discover_project(&cwd)?;
    let connected = context::connect(&project, &args.selection.selection(), None, None, log)?;
    let selected: Vec<&LoadedPackage> = connected
        .iter()
        .flat_map(|built| built.group.packages.iter().copied())
        .collect();
    check_request(&feature_roots(&selected), &features)?;

    // The tree shows what a build would use, the locked versions among it.
    let held = ccpm_build::read_lockfile(&project)
        .map_err(context::advised_on_lock)?
        .unwrap_or_default();
    for built in &connected {
        let target = context::require_toolchain(&built.plugin, &built.group.target)?.target;
        let active = activate(&feature_roots(&built.group.packages), &target, &features)?;
        let lockfile =
            ccpm_build::resolve_project(&project, &target, &built.plugin, &held, Some(&active))
                .map_err(context::advised_on_lock)
                .context("resolving dependencies")?;
        // The lockfile holds every feature, the tree the ones asked for.
        let lockfile = active.restrict(&lockfile);
        for package in &built.group.packages {
            println!("{}", package.name());
            // A workspace lists its members, while a lone package is not in its own lockfile.
            let own = if project.workspace().is_some() {
                lockfile
                    .packages
                    .iter()
                    .find(|locked| locked.name == package.name())
                    .map(|locked| locked.dependencies.clone())
                    .unwrap_or_default()
            } else {
                root_dependencies(&lockfile.packages)
            };
            print_children(&own, &lockfile.packages, "");
        }
    }
    Ok(())
}

/// Names of packages that are not depended on by any other locked package.
fn root_dependencies(packages: &[LockedPackage]) -> Vec<String> {
    let children: BTreeSet<&str> = packages
        .iter()
        .flat_map(|package| package.dependencies.iter().map(String::as_str))
        .collect();
    packages
        .iter()
        .filter(|package| !children.contains(package.name.as_str()))
        .map(|package| package.name.clone())
        .collect()
}

/// Print each dependency of `names` and its subtree, under `prefix`.
fn print_children(names: &[String], packages: &[LockedPackage], prefix: &str) {
    let last_index = names.len().saturating_sub(1);
    for (index, name) in names.iter().enumerate() {
        print_subtree(name, packages, prefix, index == last_index);
    }
}

/// Recursively print a dependency and its subtree.
fn print_subtree(name: &str, packages: &[LockedPackage], prefix: &str, last: bool) {
    let connector = if last { "└── " } else { "├── " };
    let Some(package) = packages.iter().find(|package| package.name == name) else {
        println!("{prefix}{connector}{name} (unresolved)");
        return;
    };
    println!(
        "{prefix}{connector}{name} {} ({})",
        package.version,
        source_label(&package.source),
    );

    let child_prefix = format!("{prefix}{}", if last { "    " } else { "│   " });
    print_children(&package.dependencies, packages, &child_prefix);
}

/// A human-readable label for a locked dependency's source.
fn source_label(source: &LockedSource) -> &'static str {
    match source {
        LockedSource::Registry { .. } => "registry",
        LockedSource::Git { .. } => "git",
        LockedSource::Path { .. } => "path",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_dependency_is_labelled_without_a_merge_mode() {
        let source = LockedSource::Path {
            path: "displaylib".into(),
        };
        assert_eq!(source_label(&source), "path");
    }
}
