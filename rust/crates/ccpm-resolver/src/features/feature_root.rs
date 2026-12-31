//! A package a graph starts from.

use std::path::Path;

use ccpm_manifest::Manifest;

/// A package the features of a command are asked of.
#[derive(Debug, Clone, Copy)]
pub struct FeatureRoot<'a> {
    /// The directory of its manifest.
    pub directory: &'a Path,
    /// Its manifest, completed from its workspace.
    pub manifest: &'a Manifest,
}
