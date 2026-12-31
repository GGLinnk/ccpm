//! The ccpm plugin store, discovery, and subprocess execution.
//!
//! A plugin is an out-of-process executable that implements ccpm's backend
//! capabilities. This crate owns the per-user store of installed plugins,
//! parses each plugin's `plugin.toml`, and runs a plugin as a child process
//! through [`ProcessBackend`], which speaks the host/plugin wire protocol.

mod connection;
mod error;
mod installed;
mod manifest;
mod process_backend;
mod store;

pub use ccpm_plugin_protocol::{Capability, PROTOCOL_VERSION};
pub use error::{Error, Result};
pub use installed::InstalledPlugin;
pub use manifest::{MANIFEST_FILE_NAME, PluginManifest};
pub use process_backend::ProcessBackend;
pub use store::PluginStore;
