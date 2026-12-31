//! A package source offering a fixed set of packages.

use ccpm_backend::{PackageBackend, PackageMeta, PinnedPackage, Result as BackendResult};
use ccpm_core::BackendKind;

/// A package source offering one version of each of its packages, and what is installed from it.
pub struct Source {
    /// What it offers.
    pub offered: Vec<PackageMeta>,
    /// What is installed from it.
    pub installed: Vec<PinnedPackage>,
    /// Whether it can be reached to say what it offers.
    pub reachable: bool,
}

impl Source {
    /// A source offering these packages, none of which is installed.
    pub fn offering(offered: Vec<PackageMeta>) -> Self {
        Source {
            offered,
            installed: Vec::new(),
            reachable: true,
        }
    }

    /// The same source with these copies installed.
    pub fn holding(mut self, installed: &[PackageMeta]) -> Self {
        self.installed = installed
            .iter()
            .map(|meta| PinnedPackage {
                name: meta.name.clone(),
                version: meta.version.clone(),
                checksum: meta.checksum.clone(),
            })
            .collect();
        self
    }
}

impl PackageBackend for Source {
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
        if !self.reachable {
            return Err(ccpm_backend::Error::Plugin {
                message: format!("the source cannot say what it offers of {name}"),
            });
        }
        Ok(self.offered.iter().find(|meta| meta.name == name).cloned())
    }
    fn installed(&self, name: &str) -> BackendResult<Option<PinnedPackage>> {
        Ok(self
            .installed
            .iter()
            .find(|copy| copy.name == name)
            .cloned())
    }
    fn ensure_installed(&self, _packages: &[String]) -> BackendResult<()> {
        Ok(())
    }
    fn install(&self, _packages: &[PinnedPackage]) -> BackendResult<()> {
        Ok(())
    }
}

/// A package as a source offers it, its checksum made from its version.
pub fn offered(name: &str, version: &str, depends: &[&str]) -> PackageMeta {
    PackageMeta {
        name: name.to_owned(),
        version: version.to_owned(),
        checksum: Some(format!("sum-of-{version}")),
        depends: depends.iter().map(|name| (*name).to_owned()).collect(),
    }
}
