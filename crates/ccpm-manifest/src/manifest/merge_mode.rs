//! Library merge strategy.

use serde::{Deserialize, Serialize};

/// How a library dependency is combined into its consumer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MergeMode {
    /// Compile the library's sources directly into the consumer.
    #[default]
    Source,
    /// Link the library as a prebuilt static archive. Reserved; not built in M1.
    Static,
}
