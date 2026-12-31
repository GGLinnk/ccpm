//! What a successful build produced.

use std::path::PathBuf;

/// The outcome of a successful build.
#[derive(Debug, Clone)]
pub struct BuildReport {
    /// The produced artifact.
    pub artifact: PathBuf,
    /// The linked ELF.
    pub elf: PathBuf,
    /// The number of translation units compiled this run.
    pub compiled: usize,
    /// The number of translation units already up to date.
    pub up_to_date: usize,
}
