//! The `toolchain` subcommand.

use anyhow::{Context, Result};
use ccpm_backend::PackageBackend;
use ccpm_core::{BackendKind, Target};

use crate::cli::{ToolchainArgs, ToolchainCommand};
use crate::context;

/// Manage a backend-provided toolchain.
pub fn run(args: &ToolchainArgs) -> Result<()> {
    let cwd = std::env::current_dir().context("determining the current directory")?;
    let backend = context::resolve_backend(args.backend.as_deref(), &cwd)?;
    match &args.command {
        ToolchainCommand::Status => status(&backend),
        ToolchainCommand::Install { target } => install(&backend, target),
    }
}

/// Report whether the backend plugin can start, which for devkitPro it can
/// only do once its toolchain is installed.
fn status(backend: &BackendKind) -> Result<()> {
    match context::resolve_plugin(backend) {
        Ok(_plugin) => println!("the {backend} plugin started; its toolchain is available"),
        Err(error) => {
            println!("the {backend} toolchain is not available: {error:#}");
            println!("run `ccpm toolchain install`");
        }
    }
    Ok(())
}

/// Install a console's toolchain group through the backend plugin.
///
/// The group installed is `<target>-dev`, so the same command serves Switch,
/// 3DS, Wii, and GBA.
fn install(backend: &BackendKind, target_id: &str) -> Result<()> {
    let target = Target::new(target_id).context("invalid target identifier")?;
    let group = format!("{}-dev", target.as_str());
    println!("Installing the {target} toolchain ({group})...");
    let plugin = context::resolve_plugin(backend)?;
    plugin
        .ensure_installed(&[group])
        .context("installing the toolchain")?;
    println!("{target} toolchain installed");
    Ok(())
}
