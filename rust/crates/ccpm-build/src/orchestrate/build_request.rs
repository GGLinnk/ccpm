//! What a build is asked to do.

use ccpm_backend::BackendSet;
use ccpm_core::Profile;
use ccpm_toolchain::Toolchain;
use ccpm_workspace::LoadedPackage;

/// The inputs to a build.
pub struct BuildRequest<'a> {
    /// The application package to build.
    pub package: &'a LoadedPackage,
    /// The profile to build.
    pub profile: Profile,
    /// The build toolchain.
    pub toolchain: &'a dyn Toolchain,
    /// The backends executing each capability.
    pub backends: &'a BackendSet,
}
