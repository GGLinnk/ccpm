//! A dependency edge of a sparse-index record.

use serde::{Deserialize, Serialize};

/// A dependency edge recorded in an [`IndexRecord`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexDependency {
    /// The dependency's package name.
    pub name: String,
    /// The semantic-version requirement on the dependency.
    pub req: String,
}
