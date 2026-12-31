//! The artifact-packaging capability.

use std::path::PathBuf;

use ccpm_core::BackendKind;
use serde::{Deserialize, Serialize};

use crate::error::Result;

/// Application metadata embedded in a packaged artifact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppMetadata {
    /// Application title.
    pub title: String,
    /// Application author.
    pub author: String,
    /// Application version string.
    pub version: String,
}

/// Inputs for packaging a linked executable into a target's final artifact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageRequest {
    /// The linked executable to package.
    pub executable: PathBuf,
    /// The directory the final artifact is written to.
    pub output_dir: PathBuf,
    /// The base name for the artifact, without extension.
    pub package_name: String,
    /// Application metadata.
    pub metadata: AppMetadata,
    /// The application icon; the backend supplies a default when absent.
    pub icon: Option<PathBuf>,
    /// A directory of files bundled into the artifact, when the package
    /// ships one.
    pub bundle_dir: Option<PathBuf>,
}

/// Packaging a linked executable into a target's final artifact.
///
/// The artifact format is the backend's concern: the Switch backend writes a
/// NACP, builds a romfs image, and runs `elf2nro`; a backend for another
/// target produces whatever that target needs.
pub trait PackagingBackend: Send + Sync {
    /// Which backend provides this capability.
    fn kind(&self) -> BackendKind;

    /// Package a linked executable, returning the produced artifact path.
    fn package(&self, request: &PackageRequest) -> Result<PathBuf>;
}
