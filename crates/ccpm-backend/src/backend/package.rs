//! The package-management capability.

use ccpm_core::BackendKind;
use serde::{Deserialize, Serialize};

use crate::error::Result;

/// Metadata describing one resolvable package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageMeta {
    /// Package name.
    pub name: String,
    /// Package version string, as recorded by the package source.
    pub version: String,
    /// Checksum of the package archive, when the source records one.
    pub checksum: Option<String>,
    /// Names of the packages this one depends on.
    pub depends: Vec<String>,
}

/// Resolving, querying, and installing toolchain and portlib packages.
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
