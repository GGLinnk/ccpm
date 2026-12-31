//! The `remove` subcommand.

use std::fs;

use anyhow::{Context, Result};
use ccpm_workspace::LoadedPackage;

use crate::cli::RemoveArgs;

/// Remove a dependency from the project manifest.
pub fn run(args: &RemoveArgs) -> Result<()> {
    let cwd = std::env::current_dir().context("determining the current directory")?;
    let package = LoadedPackage::discover(&cwd)
        .context("no ccpm project found in the current directory or any parent")?;
    let manifest_path = package.manifest_path();

    let text = fs::read_to_string(manifest_path)
        .with_context(|| format!("reading {}", manifest_path.display()))?;
    let edited =
        ccpm_manifest::remove_dependency(&text, &args.name).context("removing the dependency")?;
    fs::write(manifest_path, edited)
        .with_context(|| format!("writing {}", manifest_path.display()))?;

    println!("Removed dependency '{}'", args.name);
    Ok(())
}
