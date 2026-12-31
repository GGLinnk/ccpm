//! The inputs of one packaging.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::backend::packaging::AppMetadata;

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
