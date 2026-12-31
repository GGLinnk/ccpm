//! The record of an installed package.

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
