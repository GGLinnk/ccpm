//! The record of an installed package and the outcome of an install attempt.

use serde::{Deserialize, Serialize};

/// A package recorded as installed in a prefix's ledger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledPackage {
    /// The package name.
    pub name: String,
    /// The installed version string.
    pub version: String,
    /// The hex-encoded SHA-256 checksum of the installed package archive.
    pub sha256: String,
}

/// The outcome of installing one package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallResult {
    /// The package was downloaded and extracted.
    Installed(InstalledPackage),
    /// The package was already present at the requested version.
    AlreadyCurrent(InstalledPackage),
}

impl InstallResult {
    /// The package this result describes.
    pub fn package(&self) -> &InstalledPackage {
        match self {
            InstallResult::Installed(package) | InstallResult::AlreadyCurrent(package) => package,
        }
    }
}
