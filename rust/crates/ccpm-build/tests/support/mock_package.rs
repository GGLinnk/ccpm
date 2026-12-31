//! A package backend with a fixed set of packages.

use ccpm_backend::{PackageBackend, PackageMeta, Result as BackendResult};
use ccpm_core::BackendKind;

use super::REGISTRY_PACKAGES;

/// A package backend resolving a fixed set of packages, all installed.
pub(super) struct MockPackage;

impl PackageBackend for MockPackage {
    fn kind(&self) -> BackendKind {
        BackendKind::native()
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
            version: "0.5.0-1".to_owned(),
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
