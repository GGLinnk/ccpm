//! The `toolchain` subcommand.

use anyhow::{Context, Result};
use ccpm_backend::{Error as BackendError, PackageBackend};
use ccpm_core::{BackendKind, Target};
use ccpm_logging::LogSettings;

use crate::cli::{ToolchainArgs, ToolchainCommand};
use crate::context;

/// Manage a backend-provided toolchain.
pub fn run(args: &ToolchainArgs, log: &LogSettings) -> Result<()> {
    let cwd = std::env::current_dir().context("determining the current directory")?;
    let backend = context::resolve_backend(args.backend.as_deref(), &cwd)?;
    match &args.command {
        ToolchainCommand::Status => status(&backend, log),
        ToolchainCommand::Install { target } => install(&backend, target, log),
    }
}

/// Report whether the backend plugin has a toolchain installed.
fn status(backend: &BackendKind, log: &LogSettings) -> Result<()> {
    match context::resolve_plugin(backend, log)?.require_toolchain() {
        Ok(_) => println!("the {backend} toolchain is installed"),
        Err(BackendError::ToolchainNotInstalled) => {
            println!("the {backend} toolchain is not installed");
            println!("run `ccpm toolchain install`");
        }
        Err(error) => return Err(error).context("querying the toolchain status"),
    }
    Ok(())
}

/// Install a console's toolchain group through the backend plugin.
///
/// The group installed is `<target>-dev`, so the same command serves Switch,
/// 3DS, Wii, and GBA.
fn install(backend: &BackendKind, target_id: &str, log: &LogSettings) -> Result<()> {
    let target = Target::new(target_id).context("invalid target identifier")?;
    let group = format!("{}-dev", target.as_str());
    println!("Installing the {target} toolchain ({group})...");
    let plugin = context::resolve_plugin(backend, log)?;
    plugin
        .ensure_installed(&[group])
        .context("installing the toolchain")?;
    println!("{target} toolchain installed");
    Ok(())
}
