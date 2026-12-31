//! What running a build graph did.

use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::error::Error;

/// What one execution of a build graph compiled, and what it could not make.
#[derive(Debug, Default)]
pub(crate) struct Execution {
    /// How many units this execution compiled.
    pub compiled: usize,
    /// How many units were already up to date.
    pub up_to_date: usize,
    /// The outputs of the steps that failed, or that needed one that did.
    pub unmade: BTreeSet<PathBuf>,
    /// The failure of each step that failed.
    pub failures: Vec<Error>,
}
