//! One build a lockfile is resolved for.

use ccpm_backend::PackageBackend;
use ccpm_core::Target;
use ccpm_resolver::ActiveFeatures;

/// A target, and the package backend that serves its registry packages.
pub struct LockTarget<'a> {
    /// The target resolved for.
    pub target: Target,
    /// The backend resolving it.
    pub packages: &'a dyn PackageBackend,
    /// What is going to be built, whose locked packages alone have to be available.
    ///
    /// None requires every locked package.
    pub needed: Option<&'a ActiveFeatures>,
}
