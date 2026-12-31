//! The `login` subcommand.

use std::fs;

use anyhow::{Context, Result};

use crate::cli::LoginArgs;
use crate::commands::publish::token_path;

/// Store a ccpkg API token for later publishes.
pub fn run(args: &LoginArgs) -> Result<()> {
    let path = token_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    }
    fs::write(&path, args.token.trim()).with_context(|| format!("writing {}", path.display()))?;
    println!("Stored the ccpkg API token");
    Ok(())
}
