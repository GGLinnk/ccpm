//! The dependency-ordered output of resolution.

use crate::resolve::ResolvedPackage;

/// A resolved set of packages, ordered so dependencies precede dependents.
#[derive(Debug, Clone, Default)]
pub struct ResolutionPlan {
    packages: Vec<ResolvedPackage>,
    roots: Vec<String>,
}

impl ResolutionPlan {
    /// Build a plan from its ordered packages and requested root names.
    pub(crate) fn new(packages: Vec<ResolvedPackage>, roots: Vec<String>) -> Self {
        ResolutionPlan { packages, roots }
    }

    /// The packages to install, dependencies first.
    pub fn packages(&self) -> &[ResolvedPackage] {
        &self.packages
    }

    /// The package names the request expanded to before dependency closure.
    pub fn roots(&self) -> &[String] {
        &self.roots
    }

    /// The number of packages in the plan.
    pub fn len(&self) -> usize {
        self.packages.len()
    }

    /// Whether the plan installs nothing.
    pub fn is_empty(&self) -> bool {
        self.packages.is_empty()
    }
}
