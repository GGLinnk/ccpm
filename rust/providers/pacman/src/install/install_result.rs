//! The outcome of installing one package.

use crate::install::InstalledPackage;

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
