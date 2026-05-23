//! The `toolchain` subcommand.

use anyhow::{Context, Result};
use ccpm_backend::PackageBackend;
use ccpm_core::Target;

use crate::cli::{ToolchainArgs, ToolchainCommand};
use crate::context;

/// Manage the devkitPro toolchain.
pub fn run(args: &ToolchainArgs) -> Result<()> {
    match &args.command {
        ToolchainCommand::Status => status(),
        ToolchainCommand::Install { target } => install(target),
    }
}

/// Report whether the devkitPro plugin can start, which it can only do once
/// devkitPro is installed.
fn status() -> Result<()> {
    match context::resolve_plugin(&context::default_backend()) {
        Ok(_plugin) => println!("devkitPro is available; the dkpm plugin started"),
        Err(error) => {
            println!("devkitPro is not available: {error:#}");
            println!("install devkitPro, then run `ccpm toolchain install`");
        }
    }
    Ok(())
}

/// Install a console's toolchain group through the devkitPro plugin.
///
/// The group installed is `<target>-dev`, so the same command serves Switch,
/// 3DS, Wii, and GBA.
fn install(target_id: &str) -> Result<()> {
    let target = Target::new(target_id).context("invalid target identifier")?;
    let group = format!("{}-dev", target.as_str());
    println!("Installing the {target} toolchain ({group})...");
    let plugin = context::resolve_plugin(&context::default_backend())?;
    plugin
        .ensure_installed(&[group])
        .context("installing the toolchain")?;
    println!("{target} toolchain installed");
    Ok(())
}
