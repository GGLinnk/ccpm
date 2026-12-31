//! What a build is asked to do.

use ccpm_backend::Diagnostic;
use ccpm_core::Profile;
use ccpm_workspace::Project;

use crate::orchestrate::TargetBuild;

/// The inputs to a build.
pub struct BuildRequest<'a> {
    /// The project built, whose root holds the lockfile and the `target` directory.
    pub project: &'a Project,
    /// The profile to build.
    pub profile: Profile,
    /// What is built for each target and backend.
    pub targets: &'a [TargetBuild<'a>],
    /// Receives what the tools of the build report, warnings among it, as each step ends.
    pub on_diagnostic: &'a (dyn Fn(&Diagnostic) + Sync),
}
