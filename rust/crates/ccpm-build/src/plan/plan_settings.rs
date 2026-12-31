//! What every package of one build is planned with.

use ccpm_core::{BackendKind, Profile, Target};
use ccpm_manifest::ProfileConfig;
use ccpm_resolver::ActiveFeatures;
use ccpm_toolchain::Toolchain;

use crate::plan::BuildLayout;

/// The inputs every package of one build is planned with.
pub(crate) struct PlanSettings<'a> {
    /// The target built for.
    pub target: &'a Target,
    /// The profile built.
    pub profile: Profile,
    /// The configuration of the profile.
    pub profile_config: &'a ProfileConfig,
    /// The toolchain, for its flags, defines, directories and libraries.
    pub toolchain: &'a dyn Toolchain,
    /// The backend that will run the build.
    pub backend: BackendKind,
    /// The one directory every output goes to.
    pub layout: &'a BuildLayout,
    /// The features and optional dependencies the build activates.
    pub features: &'a ActiveFeatures,
}
