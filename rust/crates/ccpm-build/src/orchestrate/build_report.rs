//! What a successful build produced.

use crate::orchestrate::BuiltPackage;

/// The outcome of a successful build.
#[derive(Debug, Clone, Default)]
pub struct BuildReport {
    /// What was made for each selected package, a source-merged library having nothing of its own.
    pub packages: Vec<BuiltPackage>,
    /// The number of translation units compiled this run.
    pub compiled: usize,
    /// The number of translation units already up to date.
    pub up_to_date: usize,
}
