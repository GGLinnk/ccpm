//! The metadata of a resolvable package.

use serde::{Deserialize, Serialize};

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
