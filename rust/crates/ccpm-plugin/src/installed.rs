//! A plugin discovered in the store.

use std::path::{Path, PathBuf};

use crate::PROTOCOL_VERSION;
use crate::manifest::PluginManifest;

/// A plugin present in the store: its manifest and where it resides.
#[derive(Debug, Clone)]
pub struct InstalledPlugin {
    manifest: PluginManifest,
    root: PathBuf,
}

impl InstalledPlugin {
    /// Build a handle from a parsed manifest and the plugin's root directory.
    pub(crate) fn new(manifest: PluginManifest, root: PathBuf) -> Self {
        InstalledPlugin { manifest, root }
    }

    /// The plugin's declared manifest.
    pub fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    /// The plugin's root directory, where its `plugin.toml` lives.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The path to the plugin's executable, named `ccpm-plugin-<name>`.
    pub fn executable(&self) -> PathBuf {
        self.root.join(format!(
            "ccpm-plugin-{}{}",
            self.manifest.name,
            std::env::consts::EXE_SUFFIX,
        ))
    }

    /// Whether the plugin speaks a protocol version this ccpm supports.
    pub fn is_protocol_compatible(&self) -> bool {
        self.manifest.protocol_version == PROTOCOL_VERSION
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a handle for a plugin named `name` rooted at `root`.
    fn installed(name: &str, root: &str) -> InstalledPlugin {
        let manifest = PluginManifest::from_toml_str(&format!(
            "[plugin]\nname = \"{name}\"\nversion = \"0.1.0\"\n\
             protocol-version = {PROTOCOL_VERSION}\n",
        ))
        .unwrap();
        InstalledPlugin::new(manifest, PathBuf::from(root))
    }

    #[test]
    fn executable_is_named_after_the_plugin_inside_its_root() {
        let plugin = installed("dkpm", "/store/dkpm");
        let expected = Path::new("/store/dkpm")
            .join(format!("ccpm-plugin-dkpm{}", std::env::consts::EXE_SUFFIX));
        assert_eq!(plugin.executable(), expected);
    }
}
