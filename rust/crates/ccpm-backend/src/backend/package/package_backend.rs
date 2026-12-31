//! The package-management capability.

use ccpm_core::BackendKind;

use crate::backend::package::PackageMeta;
use crate::error::Result;

/// Resolving, querying, and installing toolchain and library packages.
pub trait PackageBackend: Send + Sync {
    /// Which backend provides this capability.
    fn kind(&self) -> BackendKind;

    /// Refresh the local copy of the package indexes.
    fn refresh_indexes(&self) -> Result<()>;

    /// Search the indexes for packages matching a query.
    fn search(&self, query: &str) -> Result<Vec<PackageMeta>>;

    /// Resolve the metadata of a package by exact name.
    fn resolved_meta(&self, name: &str) -> Result<Option<PackageMeta>>;

    /// Whether a package is currently installed.
    fn installed(&self, name: &str) -> Result<bool>;

    /// Ensure every named package is installed, installing or reporting the
    /// missing ones as the backend allows.
    fn ensure_installed(&self, packages: &[String]) -> Result<()>;
}
