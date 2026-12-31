//! What makes a loaded package one that can be built.

use ccpm_manifest::{Package, PackageKind};
use ccpm_workspace::LoadedPackage;

use crate::error::{Error, Result};

/// The `[package]` table of an application, refusing any other manifest.
pub(crate) fn application_package(loaded: &LoadedPackage) -> Result<&Package> {
    loaded
        .manifest()
        .package
        .as_ref()
        .filter(|package| package.kind == PackageKind::App)
        .ok_or_else(|| Error::NotAnApplication {
            manifest_path: loaded.manifest_path().to_path_buf(),
        })
}
