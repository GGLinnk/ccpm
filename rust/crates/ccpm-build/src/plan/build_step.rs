//! One step of a build graph.

use crate::plan::StepAction;

/// One step of a build: what it does, and for which package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BuildStep {
    /// The package the step belongs to.
    pub package: String,
    /// What the step does.
    pub action: StepAction,
}
