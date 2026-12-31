//! The `add` subcommand.

use std::fs;

use anyhow::{Context, Result, bail};
use ccpm_manifest::{Dependency, RegistryDependency};
use ccpm_workspace::LoadedPackage;

use crate::cli::AddArgs;

/// Add a registry dependency to the project manifest.
pub fn run(args: &AddArgs) -> Result<()> {
    let cwd = std::env::current_dir().context("determining the current directory")?;
    let package = LoadedPackage::discover(&cwd)
        .context("no ccpm project found in the current directory or any parent")?;
    let manifest_path = package.manifest_path();

    let text = fs::read_to_string(manifest_path)
        .with_context(|| format!("reading {}", manifest_path.display()))?;
    let name = &args.package.name;
    let version = match (&args.package.version, &args.version) {
        (Some(_), Some(_)) => {
            bail!("the version of {name} is given twice, after `@` and by `--version`")
        }
        (written, option) => written.as_ref().or(option.as_ref()),
    };
    // A version with no other settings serializes as the bare-string shorthand;
    // anything else needs the detailed table.
    let dependency = match (version, &args.links) {
        (Some(version), None) => Dependency::Version(version.clone()),
        (version, links) => Dependency::Registry(RegistryDependency {
            version: version.cloned(),
            links: links.clone(),
            ..RegistryDependency::default()
        }),
    };
    let edited =
        ccpm_manifest::add_dependency(&text, name, &dependency).context("adding the dependency")?;
    fs::write(manifest_path, edited)
        .with_context(|| format!("writing {}", manifest_path.display()))?;

    println!("Added dependency '{name}'");
    Ok(())
}
