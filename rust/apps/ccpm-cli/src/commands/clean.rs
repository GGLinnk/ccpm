//! The `clean` subcommand.

use std::fs;

use anyhow::{Context, Result};

use crate::context;

/// Remove the build output directory of the current project, the one of its root.
pub fn run() -> Result<()> {
    let cwd = std::env::current_dir().context("determining the current directory")?;
    let project = context::discover_project(&cwd)?;

    let target = project.root().join("target");
    if target.is_dir() {
        fs::remove_dir_all(&target).with_context(|| format!("removing {}", target.display()))?;
        println!("Removed {}", target.display());
    } else {
        println!("Nothing to clean");
    }
    Ok(())
}
