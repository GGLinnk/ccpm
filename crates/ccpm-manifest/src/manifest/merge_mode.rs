//! Library merge strategy.

use serde::{Deserialize, Serialize};

/// How a library dependency is combined into its consumer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MergeMode {
    /// Compile the library into its own static archive and link it, the way
    /// cargo builds a dependency crate.
    #[default]
    Static,
    /// Compile the library's sources directly into the consumer, inlining it
    /// rather than linking a separate archive.
    Source,
}
