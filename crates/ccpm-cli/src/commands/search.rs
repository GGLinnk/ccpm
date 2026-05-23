//! The `search` subcommand.

use anyhow::{Context, Result};
use ccpm_backend::PackageBackend;

use crate::cli::SearchArgs;
use crate::context;

/// Search the package index for matching package names.
pub fn run(args: &SearchArgs) -> Result<()> {
    let plugin = context::resolve_plugin(&context::default_backend())?;
    let matches = plugin
        .search(&args.query)
        .context("searching the package index")?;
    if matches.is_empty() {
        println!("no packages match {:?}", args.query);
        return Ok(());
    }
    for package in matches {
        println!("{} {}", package.name, package.version);
    }
    Ok(())
}
