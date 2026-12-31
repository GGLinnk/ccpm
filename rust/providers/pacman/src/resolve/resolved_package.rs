//! One package of a resolution.

/// One package selected for installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPackage {
    /// The package name.
    pub name: String,
    /// The package version string.
    pub version: String,
    /// The package archive file name, relative to the repository base URL.
    pub file_name: String,
    /// The hex-encoded SHA-256 checksum of the package archive.
    pub sha256: String,
}
