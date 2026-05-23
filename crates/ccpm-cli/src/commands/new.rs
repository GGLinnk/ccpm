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
    fs::create_dir_all(project_dir)
        .with_context(|| format!("creating {}", project_dir.display()))?;
    scaffold::write_manifest(project_dir, &args.name)?;
    scaffold::write_source_stub(project_dir)?;
    println!("Created ccpm project '{}'", args.name);
    Ok(())
}
