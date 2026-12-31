//! The part of a build that one toolchain and one set of backends run.

use ccpm_backend::BackendSet;
use ccpm_toolchain::Toolchain;
use ccpm_workspace::LoadedPackage;

/// The packages of a project built for one target by one backend.
pub struct TargetBuild<'a> {
    /// The toolchain, which names the target.
    pub toolchain: &'a dyn Toolchain,
    /// The backends executing each capability.
    pub backends: &'a BackendSet,
    /// The packages to build, each with what it depends on.
    pub packages: &'a [&'a LoadedPackage],
}
