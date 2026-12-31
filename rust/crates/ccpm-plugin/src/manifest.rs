//! The `plugin.toml` manifest a plugin declares itself with.

use std::path::Path;

use ccpm_core::Target;
use ccpm_plugin_protocol::Capability;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// The file name a plugin's manifest is stored under.
pub const MANIFEST_FILE_NAME: &str = "plugin.toml";

/// A parsed `plugin.toml`: a plugin's self-declaration.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct PluginManifest {
    /// The plugin name, unique within a store.
    pub name: String,
    /// The plugin's own version string.
    pub version: String,
    /// The host/plugin protocol version the plugin speaks.
    pub protocol_version: u32,
    /// The build targets the plugin provides.
    #[serde(default)]
    pub targets: Vec<Target>,
    /// The backend capabilities the plugin implements.
    #[serde(default)]
    pub capabilities: Vec<Capability>,
}

/// The `[plugin]` table wrapper that `plugin.toml` is structured with.
#[derive(Debug, Deserialize)]
struct ManifestFile {
    plugin: PluginManifest,
}

impl PluginManifest {
    /// Parse a manifest from the text of a `plugin.toml`.
    pub fn from_toml_str(text: &str) -> core::result::Result<Self, toml::de::Error> {
        toml::from_str::<ManifestFile>(text).map(|file| file.plugin)
    }

    /// Read and parse the `plugin.toml` inside a plugin directory.
    pub fn from_dir(dir: &Path) -> Result<Self> {
        let path = dir.join(MANIFEST_FILE_NAME);
        let text = std::fs::read_to_string(&path).map_err(|source| Error::Io {
            operation: "reading the plugin manifest",
            path: path.clone(),
            source,
        })?;
        Self::from_toml_str(&text).map_err(|source| Error::Manifest { path, source })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DKPM_MANIFEST: &str = "\
[plugin]
name = \"dkpm\"
version = \"0.2.0\"
protocol-version = 2
targets = [\"switch\"]
capabilities = [\"package\", \"build\", \"packaging\", \"debug\"]
";

    #[test]
    fn parses_every_field() {
        let manifest = PluginManifest::from_toml_str(DKPM_MANIFEST).unwrap();
        assert_eq!(manifest.name, "dkpm");
        assert_eq!(manifest.version, "0.2.0");
        assert_eq!(manifest.protocol_version, 2);
        assert_eq!(manifest.targets, [Target::new("switch").unwrap()]);
        assert_eq!(manifest.capabilities.len(), 4);
        assert!(manifest.capabilities.contains(&Capability::Packaging));
    }

    #[test]
    fn targets_and_capabilities_default_to_empty() {
        let manifest = PluginManifest::from_toml_str(
            "[plugin]\nname = \"bare\"\nversion = \"0.1.0\"\nprotocol-version = 1\n",
        )
        .unwrap();
        assert!(manifest.targets.is_empty());
        assert!(manifest.capabilities.is_empty());
    }

    #[test]
    fn a_capability_of_a_later_release_does_not_hide_the_plugin() {
        let manifest = PluginManifest::from_toml_str(
            "[plugin]\nname = \"later\"\nversion = \"0.1.0\"\nprotocol-version = 9\n\
             capabilities = [\"build\", \"a-later-capability\"]\n",
        )
        .unwrap();

        assert_eq!(manifest.name, "later");
        assert_eq!(
            manifest.capabilities,
            [Capability::Build, Capability::Unrecognized]
        );
    }

    #[test]
    fn rejects_a_manifest_without_a_name() {
        assert!(PluginManifest::from_toml_str("[plugin]\nversion = \"0.1.0\"\n").is_err());
    }
}
