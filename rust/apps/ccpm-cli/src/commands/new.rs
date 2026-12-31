//! The `new` subcommand.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};

use crate::cli::NewArgs;
use crate::commands::scaffold;

/// Create a new ccpm project in a new directory.
pub fn run(args: &NewArgs) -> Result<()> {
    let project_dir = Path::new(&args.name);
    if project_dir.exists() {
        bail!("{} already exists", project_dir.display());
    }
    let manifest = scaffold::default_manifest(&args.name)?;
    fs::create_dir_all(project_dir)
        .with_context(|| format!("creating {}", project_dir.display()))?;
    scaffold::write_manifest(project_dir, &manifest)?;
    scaffold::write_source_stub(project_dir)?;
    println!("Created ccpm project '{}'", args.name);
    Ok(())
}
