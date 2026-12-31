//! A resolved lockfile entry.

use serde::{Deserialize, Serialize};

use crate::lockfile::LockedSource;

/// One resolved package recorded in `ccpm.lock`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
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

impl LockedPackage {
    /// Whether `other` records the same dependency, whatever version or commit each resolved to.
    ///
    /// The name and the source as the manifest states it are compared.
    pub fn is_same_dependency(&self, other: &LockedPackage) -> bool {
        self.name == other.name
            && match (&self.source, &other.source) {
                (LockedSource::Registry { .. }, LockedSource::Registry { .. }) => true,
                (
                    LockedSource::Git { git, rev, .. },
                    LockedSource::Git {
                        git: other_git,
                        rev: other_rev,
                        ..
                    },
                ) => git == other_git && rev == other_rev,
                (LockedSource::Path { path }, LockedSource::Path { path: other_path }) => {
                    path == other_path
                }
                _ => false,
            }
    }
}
