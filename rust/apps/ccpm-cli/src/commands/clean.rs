//! The `clean` subcommand.

use std::fs;

use anyhow::{Context, Result};
use ccpm_workspace::LoadedPackage;

/// Remove the build output directory of the current project.
pub fn run() -> Result<()> {
    let cwd = std::env::current_dir().context("determining the current directory")?;
    let package = LoadedPackage::discover(&cwd)
        .context("no ccpm project found in the current directory or any parent")?;

    let target = package.root().join("target");
    if target.is_dir() {
        fs::remove_dir_all(&target).with_context(|| format!("removing {}", target.display()))?;
        println!("Removed {}", target.display());
    } else {
        println!("Nothing to clean");
    }
    Ok(())
}
