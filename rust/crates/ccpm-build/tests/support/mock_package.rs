//! A package backend offering a fixed set of packages at one version, and what it installed.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use ccpm_backend::{PackageBackend, PackageMeta, PinnedPackage, Result as BackendResult};
use ccpm_core::BackendKind;

use super::REGISTRY_PACKAGES;

/// The packages installed, the version of each by name.
pub type Installed = Arc<Mutex<BTreeMap<String, String>>>;

/// A package backend resolving a fixed set of packages.
pub struct MockPackage {
    /// The backend it goes by.
    pub kind: BackendKind,
    /// The version it offers of every package.
    pub version: String,
    /// What it installed.
    pub installed: Installed,
}

impl PackageBackend for MockPackage {
    fn kind(&self) -> BackendKind {
        self.kind.clone()
    }
    fn refresh_indexes(&self) -> BackendResult<()> {
        Ok(())
    }
    fn search(&self, _query: &str) -> BackendResult<Vec<PackageMeta>> {
        Ok(Vec::new())
    }
    fn resolved_meta(&self, name: &str) -> BackendResult<Option<PackageMeta>> {
        Ok(REGISTRY_PACKAGES.contains(&name).then(|| PackageMeta {
            name: name.to_owned(),
            version: self.version.clone(),
            checksum: None,
            depends: Vec::new(),
        }))
    }
    fn installed(&self, name: &str) -> BackendResult<Option<PinnedPackage>> {
        let version = self.installed.lock().unwrap().get(name).cloned();
        Ok(version.map(|version| PinnedPackage {
            name: name.to_owned(),
            version,
            checksum: None,
        }))
    }
    fn ensure_installed(&self, _packages: &[String]) -> BackendResult<()> {
        // A build installs exact versions, and nothing these names would bring with them.
        Err(ccpm_backend::Error::ToolchainNotInstalled)
    }
    fn install(&self, packages: &[PinnedPackage]) -> BackendResult<()> {
        let mut installed = self.installed.lock().unwrap();
        for package in packages {
            installed.insert(package.name.clone(), package.version.clone());
        }
        Ok(())
    }
}
