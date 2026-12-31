//! One build a lockfile is resolved for.

use ccpm_backend::PackageBackend;
use ccpm_core::Target;

/// A target, and the package backend that serves its registry packages.
pub struct LockTarget<'a> {
    /// The target resolved for.
    pub target: Target,
    /// The backend resolving it.
    pub packages: &'a dyn PackageBackend,
}
