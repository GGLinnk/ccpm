//! The `init` subcommand.

use anyhow::{Context, Result, bail};
use ccpm_manifest::MANIFEST_FILE_NAME;

use crate::cli::InitArgs;
use crate::commands::scaffold;

/// Add a ccpm.toml to an existing project directory.
pub fn run(args: &InitArgs) -> Result<()> {
    let project_dir = &args.path;
    if !project_dir.is_dir() {
        bail!("{} is not a directory", project_dir.display());
    }
    if project_dir.join(MANIFEST_FILE_NAME).exists() {
        bail!("{} already has a ccpm.toml", project_dir.display());
    }

    let name = project_dir
        .canonicalize()
        .ok()
        .and_then(|absolute| {
            absolute
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .context("determining the project name from the directory")?;

    scaffold::write_manifest(project_dir, &scaffold::default_manifest(&name)?)?;
    scaffold::write_source_stub(project_dir)?;
    println!("Initialized ccpm project '{name}'");
    Ok(())
}
