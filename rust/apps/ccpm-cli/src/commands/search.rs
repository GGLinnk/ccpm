//! The `search` subcommand.

use anyhow::{Context, Result};
use ccpm_backend::PackageBackend;
use ccpm_logging::LogSettings;

use crate::cli::SearchArgs;
use crate::context;

/// Search the package index for matching package names.
pub fn run(args: &SearchArgs, log: &LogSettings) -> Result<()> {
    let cwd = std::env::current_dir().context("determining the current directory")?;
    let backend = context::resolve_backend(args.backend.as_deref(), &cwd)?;
    let plugin = context::resolve_plugin(&backend, log)?;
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
