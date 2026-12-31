//! What a build is asked to do.

use ccpm_backend::Diagnostic;
use ccpm_core::Profile;
use ccpm_resolver::FeatureRequest;
use ccpm_workspace::Project;

use crate::lock::LockWrite;
use crate::orchestrate::{Replacement, TargetBuild};

/// The inputs to a build.
pub struct BuildRequest<'a> {
    /// The project built, whose root holds the lockfile and the `target` directory.
    pub project: &'a Project,
    /// The profile to build.
    pub profile: Profile,
    /// What is built for each target and backend.
    pub targets: &'a [TargetBuild<'a>],
    /// The features asked of the packages built.
    pub features: &'a FeatureRequest,
    /// Whether the build may change the lockfile.
    pub lock_write: LockWrite,
    /// Receives what the tools of the build report, warnings among it, as each step ends.
    pub on_diagnostic: &'a (dyn Fn(&Diagnostic) + Sync),
    /// Receives each installed package the build is about to replace.
    pub on_replacement: &'a (dyn Fn(&Replacement) + Sync),
}
