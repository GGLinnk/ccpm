//! A package reached through path dependencies.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ccpm_manifest::{Dependency, Library, Package};

/// A package reached from the consumer through path dependencies.
pub(in crate::plan) struct PathPackage {
    /// The package's `[package]` table.
    pub package: Package,
    /// The directory holding the package's manifest.
    pub directory: PathBuf,
    /// The package's `[lib]` table, absent when it has nothing to build.
    pub library: Option<Library>,
    /// The dependencies its own manifest declares that the build takes for the target.
    pub declared: BTreeMap<String, Dependency>,
    /// Indices of the packages its own manifest depends on by path.
    pub(super) dependencies: Vec<usize>,
}
