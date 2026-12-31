//! What a mirror run did.

use crate::mirror::package_failure::PackageFailure;

/// What a mirror run added, what it already had and what it could not add.
#[derive(Debug, Default)]
pub struct MirrorReport {
    /// Versions newly mirrored into the registry.
    pub mirrored: usize,
    /// Versions already present, left untouched.
    pub already_present: usize,
    /// Packages that could not be mirrored, each with its cause.
    pub failures: Vec<PackageFailure>,
}

impl MirrorReport {
    /// Whether another run, before the next due one, could mirror a package this one could not.
    ///
    /// A package the registry cannot store stays one until its source changes.
    pub fn worth_retrying(&self) -> bool {
        self.failures
            .iter()
            .any(|failure| !failure.cause.is_lasting())
    }
}
