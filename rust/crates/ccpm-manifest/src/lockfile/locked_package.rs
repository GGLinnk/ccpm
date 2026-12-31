//! A resolved lockfile entry.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// One resolved package recorded in `ccpm.lock`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LockedPackage {
    /// Resolved package name.
    pub name: String,
    /// Resolved version string, as reported by the package source; this may
    /// be a semantic version, a pacman version, or a git revision.
    pub version: String,
    /// SHA-256 checksum of the resolved package, when one is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksum: Option<String>,
    /// Names of the packages this one depends on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dependencies: Vec<String>,
    /// Where the package was resolved from.
    pub source: LockedSource,
}

/// The origin a locked package was resolved from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LockedSource {
    /// A package resolved through a provider/registry.
    Registry {
        /// The full package name as resolved from the registry.
        registry: String,
    },
    /// A git repository pinned to an exact revision.
    Git {
        /// The repository URL.
        git: String,
        /// The exact revision checked out.
        rev: String,
    },
    /// A local filesystem path.
    Path {
        /// The dependency path, relative to the manifest.
        path: PathBuf,
    },
}
