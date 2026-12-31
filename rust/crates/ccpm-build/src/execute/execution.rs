//! What running a build graph did.

/// The compile counts of one execution of a build graph.
#[derive(Debug, Default)]
pub(crate) struct Execution {
    /// How many units this execution compiled.
    pub compiled: usize,
    /// How many units were already up to date.
    pub up_to_date: usize,
}
