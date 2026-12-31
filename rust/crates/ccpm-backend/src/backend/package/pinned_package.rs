//! One version of one package.

use serde::{Deserialize, Serialize};

/// A package at one version, as it is installed or is to be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinnedPackage {
    /// Package name.
    pub name: String,
    /// Package version string, as recorded by the package source.
    pub version: String,
    /// Checksum of the package archive, when one is recorded.
    pub checksum: Option<String>,
}

impl PinnedPackage {
    /// Whether `other` is a copy of this package.
    ///
    /// The name and version are equal, and the checksums do not differ.
    /// A side recording no checksum differs from none.
    pub fn matches(&self, other: &PinnedPackage) -> bool {
        self.name == other.name
            && self.version == other.version
            && match (&self.checksum, &other.checksum) {
                (Some(checksum), Some(other_checksum)) => checksum == other_checksum,
                _ => true,
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(version: &str, checksum: Option<&str>) -> PinnedPackage {
        PinnedPackage {
            name: "switch-glm".to_owned(),
            version: version.to_owned(),
            checksum: checksum.map(str::to_owned),
        }
    }

    #[test]
    fn a_copy_has_the_same_version_and_no_differing_checksum() {
        let recorded = package("1.0.0-1", Some("aa"));

        assert!(recorded.matches(&package("1.0.0-1", Some("aa"))));
        assert!(recorded.matches(&package("1.0.0-1", None)));
        assert!(!recorded.matches(&package("1.0.0-1", Some("bb"))));
        assert!(!recorded.matches(&package("1.0.0-2", Some("aa"))));
    }
}
