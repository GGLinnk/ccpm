//! The `add` subcommand.

use std::fs;

use anyhow::{Context, Result};
use ccpm_manifest::Dependency;
use ccpm_workspace::LoadedPackage;

use crate::cli::AddArgs;

/// Add a portlib dependency to the project manifest.
pub fn run(args: &AddArgs) -> Result<()> {
    let cwd = std::env::current_dir().context("determining the current directory")?;
    let package = LoadedPackage::discover(&cwd)
        .context("no ccpm project found in the current directory or any parent")?;
    let manifest_path = package.manifest_path();

    let text = fs::read_to_string(manifest_path)
        .with_context(|| format!("reading {}", manifest_path.display()))?;
    let dependency = Dependency::Portlib {
        portlib: args.name.clone(),
        version: args.version.clone(),
        links: args.links.clone(),
    };
    let edited = ccpm_manifest::add_dependency(&text, &args.name, &dependency)
        .context("adding the dependency")?;
    fs::write(manifest_path, edited)
        .with_context(|| format!("writing {}", manifest_path.display()))?;

    println!("Added dependency '{}'", args.name);
    Ok(())
}
