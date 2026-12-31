//! A package backend offering a fixed set of packages at one version.

use ccpm_backend::{PackageBackend, PackageMeta, Result as BackendResult};
use ccpm_core::BackendKind;

use super::REGISTRY_PACKAGES;

/// A package backend resolving a fixed set of packages, all installed.
pub struct MockPackage {
    /// The backend it goes by.
    pub kind: BackendKind,
    /// The version it offers of every package.
    pub version: String,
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
    fn installed(&self, _name: &str) -> BackendResult<bool> {
        Ok(true)
    }
    fn ensure_installed(&self, _packages: &[String]) -> BackendResult<()> {
        Ok(())
    }
}
