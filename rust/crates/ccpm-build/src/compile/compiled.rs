//! What compiling a package's sources produced.

use std::path::PathBuf;

use crate::error::Error;

/// The outcome of compiling a package's sources.
pub(crate) struct Compiled {
    /// Every object file, compiled by this run or already current.
    pub objects: Vec<PathBuf>,
    /// How many units this run compiled.
    pub compiled: usize,
    /// How many units were already up to date.
    pub up_to_date: usize,
    /// One failure for each unit that did not compile, which leaves its object unusable.
    pub failures: Vec<Error>,
}
