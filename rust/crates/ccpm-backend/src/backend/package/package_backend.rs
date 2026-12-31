//! The package-management capability.

use ccpm_core::BackendKind;

use crate::backend::package::{PackageMeta, PinnedPackage};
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

    /// The installed copy of a package, none when it is not installed.
    fn installed(&self, name: &str) -> Result<Option<PinnedPackage>>;

    /// Ensure every named package or group is installed with what it depends on.
    ///
    /// Each takes the version its source offers, installed or reported missing as the backend allows.
    fn ensure_installed(&self, packages: &[String]) -> Result<()>;

    /// Install exactly these packages at these versions, or report them missing.
    ///
    /// What they depend on is left as it is, and an installed copy of one of them is replaced.
    fn install(&self, packages: &[PinnedPackage]) -> Result<()>;
}
