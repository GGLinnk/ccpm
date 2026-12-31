//! The `tree` subcommand.

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use ccpm_manifest::{LockedPackage, LockedSource};

use crate::context::ProjectEnv;

/// Print the resolved dependency tree of the current project.
pub fn run() -> Result<()> {
    let cwd = std::env::current_dir().context("determining the current directory")?;
    let env = ProjectEnv::load(&cwd, None, None)?;
    let manifest = env.package.manifest();

    let target = env
        .plugin
        .toolchain()
        .context("the devkitPro toolchain is not installed; run `ccpm toolchain install`")?
        .target;
    let lockfile = ccpm_resolver::resolve(manifest, env.package.root(), &target, &env.plugin)
        .context("resolving dependencies")?;

    let package_name = manifest
        .package
        .as_ref()
        .map_or("(workspace)", |package| package.name.as_str());
    println!("{package_name}");

    let roots = root_dependencies(&lockfile.packages);
    let last_index = roots.len().saturating_sub(1);
    for (index, name) in roots.iter().enumerate() {
        print_subtree(name, &lockfile.packages, "", index == last_index);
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
    let last_child = package.dependencies.len().saturating_sub(1);
    for (index, child) in package.dependencies.iter().enumerate() {
        print_subtree(child, packages, &child_prefix, index == last_child);
    }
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
