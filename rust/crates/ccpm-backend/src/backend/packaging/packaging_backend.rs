//! The artifact-packaging capability.

use std::path::PathBuf;

use ccpm_core::BackendKind;

use crate::backend::packaging::PackageRequest;
use crate::error::Result;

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
