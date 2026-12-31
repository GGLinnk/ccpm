//! One package a mirror run could not add.

use crate::mirror::error::PackageError;

/// A package of the repository that was not mirrored.
#[derive(Debug)]
pub struct PackageFailure {
    /// The package name, as the repository writes it.
    pub package: String,
    /// The version the repository offers.
    pub version: String,
    /// Why it was not mirrored.
    pub cause: PackageError,
}
