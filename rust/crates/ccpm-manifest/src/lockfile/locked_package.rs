//! A resolved lockfile entry.

use serde::{Deserialize, Serialize};

use crate::lockfile::LockedSource;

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
