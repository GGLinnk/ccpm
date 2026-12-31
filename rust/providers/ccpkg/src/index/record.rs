//! A sparse-index record: one published version of a package.

use serde::{Deserialize, Serialize};

/// One published version of a package, as recorded in the sparse index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexRecord {
    /// The package name.
    pub name: String,
    /// The semantic version of this release.
    pub vers: String,
    /// The dependencies of this release.
    #[serde(default)]
    pub deps: Vec<IndexDependency>,
    /// The hex-encoded SHA-256 checksum of the package archive.
    pub cksum: String,
    /// The linker library name, when it differs from the package name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub links: Option<String>,
    /// Whether this version has been yanked: usable by an existing lockfile
    /// but never chosen for a new resolve.
    #[serde(default)]
    pub yanked: bool,
}

/// A dependency edge recorded in an [`IndexRecord`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexDependency {
    /// The dependency's package name.
    pub name: String,
    /// The semantic-version requirement on the dependency.
    pub req: String,
}
