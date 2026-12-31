//! The per-user plugin store.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::installed::InstalledPlugin;
use crate::manifest::{MANIFEST_FILE_NAME, PluginManifest};

/// File extension marking a link record: a pointer to an out-of-store plugin.
const LINK_EXTENSION: &str = "link";

/// The per-user store of installed and linked plugins.
///
/// A plugin added to the store lives as a directory `<root>/<name>/`. A plugin
/// registered from a local build via [`PluginStore::link`] is recorded as a
/// `<root>/<name>.link` file holding the absolute source path, so a developer
/// plugin is used in place without being copied.
#[derive(Debug, Clone)]
pub struct PluginStore {
    root: PathBuf,
}

impl PluginStore {
    /// Open the default store at `~/.ccpm/plugins`, creating it if absent.
    pub fn open_default() -> Result<Self> {
        let home = home::home_dir().ok_or(Error::NoHomeDir)?;
        Self::at(home.join(".ccpm").join("plugins"))
    }

    /// Open a store rooted at an explicit directory, creating it if absent.
    pub fn at(root: impl Into<PathBuf>) -> Result<Self> {
        let store = PluginStore { root: root.into() };
        std::fs::create_dir_all(&store.root).map_err(|source| Error::Io {
            operation: "creating the plugin store",
            path: store.root.clone(),
            source,
        })?;
        Ok(store)
    }

    /// The store's root directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Every plugin currently installed or linked, sorted by name.
    pub fn installed(&self) -> Result<Vec<InstalledPlugin>> {
        let mut plugins = Vec::new();
        for entry in self.entries()? {
            if let Some(plugin) = load_entry(&entry)? {
                plugins.push(plugin);
            }
        }
        plugins.sort_by(|a, b| a.manifest().name.cmp(&b.manifest().name));
        Ok(plugins)
    }

    /// The installed plugin with the given name, if present.
    pub fn get(&self, name: &str) -> Result<Option<InstalledPlugin>> {
        Ok(self
            .installed()?
            .into_iter()
            .find(|plugin| plugin.manifest().name == name))
    }

    /// Register a locally built plugin directory without copying it.
    pub fn link(&self, source: &Path) -> Result<InstalledPlugin> {
        if !source.join(MANIFEST_FILE_NAME).is_file() {
            return Err(Error::NotAPlugin {
                path: source.to_path_buf(),
            });
        }
        let manifest = PluginManifest::from_dir(source)?;
        let absolute = source.canonicalize().map_err(|err| Error::Io {
            operation: "resolving the plugin source directory",
            path: source.to_path_buf(),
            source: err,
        })?;
        let record = self.record_path(&manifest.name);
        std::fs::write(&record, absolute.to_string_lossy().as_bytes()).map_err(|err| {
            Error::Io {
                operation: "writing the plugin link record",
                path: record.clone(),
                source: err,
            }
        })?;
        Ok(InstalledPlugin::new(manifest, absolute))
    }

    /// Install a plugin into the store by copying its directory.
    pub fn install(&self, source: &Path) -> Result<InstalledPlugin> {
        if !source.join(MANIFEST_FILE_NAME).is_file() {
            return Err(Error::NotAPlugin {
                path: source.to_path_buf(),
            });
        }
        let manifest = PluginManifest::from_dir(source)?;
        if self.get(&manifest.name)?.is_some() {
            return Err(Error::AlreadyInstalled {
                name: manifest.name,
            });
        }
        let destination = self.root.join(&manifest.name);
        copy_dir(source, &destination)?;
        Ok(InstalledPlugin::new(manifest, destination))
    }

    /// Remove an installed or linked plugin by name.
    pub fn remove(&self, name: &str) -> Result<()> {
        let record = self.record_path(name);
        if record.is_file() {
            return std::fs::remove_file(&record).map_err(|source| Error::Io {
                operation: "removing the plugin link record",
                path: record,
                source,
            });
        }
        let directory = self.root.join(name);
        if directory.is_dir() {
            return std::fs::remove_dir_all(&directory).map_err(|source| Error::Io {
                operation: "removing the plugin directory",
                path: directory,
                source,
            });
        }
        Err(Error::NotInstalled {
            name: name.to_owned(),
        })
    }

    /// The link-record path for a plugin name.
    fn record_path(&self, name: &str) -> PathBuf {
        self.root.join(format!("{name}.{LINK_EXTENSION}"))
    }

    /// The direct entries of the store root.
    fn entries(&self) -> Result<Vec<PathBuf>> {
        let read = std::fs::read_dir(&self.root).map_err(|source| Error::Io {
            operation: "reading the plugin store",
            path: self.root.clone(),
            source,
        })?;
        let mut paths = Vec::new();
        for entry in read {
            let entry = entry.map_err(|source| Error::Io {
                operation: "reading the plugin store",
                path: self.root.clone(),
                source,
            })?;
            paths.push(entry.path());
        }
        Ok(paths)
    }
}

/// Load the plugin at a store entry, or `None` if the entry is not a plugin.
fn load_entry(path: &Path) -> Result<Option<InstalledPlugin>> {
    if path.is_file() && path.extension().and_then(|ext| ext.to_str()) == Some(LINK_EXTENSION) {
        let recorded = std::fs::read_to_string(path).map_err(|source| Error::Io {
            operation: "reading a plugin link record",
            path: path.to_path_buf(),
            source,
        })?;
        let target = PathBuf::from(recorded.trim());
        let manifest = PluginManifest::from_dir(&target)?;
        return Ok(Some(InstalledPlugin::new(manifest, target)));
    }
    if path.is_dir() && path.join(MANIFEST_FILE_NAME).is_file() {
        let manifest = PluginManifest::from_dir(path)?;
        return Ok(Some(InstalledPlugin::new(manifest, path.to_path_buf())));
    }
    Ok(None)
}

/// Recursively copy a directory tree into a new location.
fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to).map_err(|source| Error::Io {
        operation: "creating a plugin directory",
        path: to.to_path_buf(),
        source,
    })?;
    let entries = std::fs::read_dir(from).map_err(|source| Error::Io {
        operation: "reading the plugin source",
        path: from.to_path_buf(),
        source,
    })?;
    for entry in entries {
        let entry = entry.map_err(|source| Error::Io {
            operation: "reading the plugin source",
            path: from.to_path_buf(),
            source,
        })?;
        let entry_source = entry.path();
        let entry_target = to.join(entry.file_name());
        if entry_source.is_dir() {
            copy_dir(&entry_source, &entry_target)?;
        } else {
            std::fs::copy(&entry_source, &entry_target).map_err(|source| Error::Io {
                operation: "copying a plugin file",
                path: entry_source.clone(),
                source,
            })?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::PROTOCOL_VERSION;

    /// Write a minimal plugin directory and return its path.
    fn write_plugin(parent: &Path, name: &str) -> PathBuf {
        let dir = parent.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(MANIFEST_FILE_NAME),
            format!(
                "[plugin]\nname = \"{name}\"\nversion = \"0.1.0\"\n\
                 protocol-version = {PROTOCOL_VERSION}\n"
            ),
        )
        .unwrap();
        dir
    }

    #[test]
    fn lists_a_directory_plugin() {
        let temp = TempDir::new().unwrap();
        let store = PluginStore::at(temp.path().join("store")).unwrap();
        write_plugin(store.root(), "alpha");

        let installed = store.installed().unwrap();
        assert_eq!(installed.len(), 1);
        assert_eq!(installed[0].manifest().name, "alpha");
        assert!(installed[0].is_protocol_compatible());
    }

    #[test]
    fn links_a_plugin_without_copying_it() {
        let temp = TempDir::new().unwrap();
        let store = PluginStore::at(temp.path().join("store")).unwrap();
        let source = write_plugin(temp.path(), "beta");

        let linked = store.link(&source).unwrap();
        assert_eq!(linked.manifest().name, "beta");

        let found = store.get("beta").unwrap().expect("beta is linked");
        assert_eq!(found.root(), source.canonicalize().unwrap());
        // The source was registered in place, not copied into the store.
        assert!(!store.root().join("beta").exists());
    }

    #[test]
    fn rejects_linking_a_directory_without_a_manifest() {
        let temp = TempDir::new().unwrap();
        let store = PluginStore::at(temp.path().join("store")).unwrap();
        let empty = temp.path().join("empty");
        std::fs::create_dir(&empty).unwrap();

        assert!(matches!(
            store.link(&empty),
            Err(Error::NotAPlugin { path }) if path == empty,
        ));
    }

    #[test]
    fn removes_an_installed_plugin() {
        let temp = TempDir::new().unwrap();
        let store = PluginStore::at(temp.path().join("store")).unwrap();
        write_plugin(store.root(), "gamma");

        store.remove("gamma").unwrap();
        assert!(store.installed().unwrap().is_empty());
        assert!(matches!(
            store.remove("gamma"),
            Err(Error::NotInstalled { name }) if name == "gamma",
        ));
    }

    #[test]
    fn installs_a_plugin_by_copying_it() {
        let temp = TempDir::new().unwrap();
        let store = PluginStore::at(temp.path().join("store")).unwrap();
        let source = write_plugin(temp.path(), "delta");

        let installed = store.install(&source).unwrap();
        assert_eq!(installed.manifest().name, "delta");
        // The plugin now lives inside the store, copied from the source.
        assert!(
            store
                .root()
                .join("delta")
                .join(MANIFEST_FILE_NAME)
                .is_file()
        );
        assert!(store.get("delta").unwrap().is_some());
    }

    #[test]
    fn install_rejects_an_already_installed_plugin() {
        let temp = TempDir::new().unwrap();
        let store = PluginStore::at(temp.path().join("store")).unwrap();
        let source = write_plugin(temp.path(), "epsilon");

        store.install(&source).unwrap();
        assert!(matches!(
            store.install(&source),
            Err(Error::AlreadyInstalled { name }) if name == "epsilon",
        ));
    }

    #[test]
    fn install_rejects_a_directory_without_a_manifest() {
        let temp = TempDir::new().unwrap();
        let store = PluginStore::at(temp.path().join("store")).unwrap();
        let empty = temp.path().join("hollow");
        std::fs::create_dir(&empty).unwrap();

        assert!(matches!(
            store.install(&empty),
            Err(Error::NotAPlugin { .. }),
        ));
    }
}
