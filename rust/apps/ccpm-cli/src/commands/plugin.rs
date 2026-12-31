//! The `plugin` subcommand.

use std::path::Path;

use anyhow::{Context, Result};
use ccpm_core::Target;
use ccpm_plugin::{InstalledPlugin, PluginStore};

use crate::cli::{PluginArgs, PluginCommand};

/// Manage ccpm plugins.
pub fn run(args: &PluginArgs) -> Result<()> {
    match &args.command {
        PluginCommand::List => list(),
        PluginCommand::Add { path } => add(path),
        PluginCommand::Link { path } => link(path),
        PluginCommand::Remove { name } => remove(name),
    }
}

/// Install a plugin into the store from a directory.
fn add(path: &Path) -> Result<()> {
    let store = PluginStore::open_default().context("opening the plugin store")?;
    let plugin = store.install(path).context("installing the plugin")?;
    println!("Installed plugin '{}'", plugin.manifest().name);
    Ok(())
}

/// Print every installed plugin and the targets it provides.
fn list() -> Result<()> {
    let store = PluginStore::open_default().context("opening the plugin store")?;
    let plugins = store.installed().context("reading the plugin store")?;
    if plugins.is_empty() {
        println!("no plugins installed");
        return Ok(());
    }
    for plugin in &plugins {
        print_plugin(plugin);
    }
    Ok(())
}

/// Print one plugin's name, version, targets, and protocol compatibility.
fn print_plugin(plugin: &InstalledPlugin) {
    let manifest = plugin.manifest();
    let targets = if manifest.targets.is_empty() {
        "(none)".to_owned()
    } else {
        manifest
            .targets
            .iter()
            .map(Target::as_str)
            .collect::<Vec<_>>()
            .join(", ")
    };
    print!("{} {}  targets: {targets}", manifest.name, manifest.version);
    if !plugin.is_protocol_compatible() {
        print!("  (unsupported protocol v{})", manifest.protocol_version);
    }
    println!();
}

/// Register a locally built plugin directory in place.
fn link(path: &Path) -> Result<()> {
    let store = PluginStore::open_default().context("opening the plugin store")?;
    let plugin = store.link(path).context("linking the plugin")?;
    println!("Linked plugin '{}'", plugin.manifest().name);
    Ok(())
}

/// Remove an installed or linked plugin.
fn remove(name: &str) -> Result<()> {
    let store = PluginStore::open_default().context("opening the plugin store")?;
    store.remove(name).context("removing the plugin")?;
    println!("Removed plugin '{name}'");
    Ok(())
}
