//! The origin of a locked package.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// The origin a locked package was resolved from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LockedSource {
    /// A package resolved through a provider/registry.
    Registry {
        /// The full package name as resolved from the registry.
        registry: String,
    },
    /// A git repository pinned to an exact revision.
    Git {
        /// The repository URL.
        git: String,
        /// The exact revision checked out.
        rev: String,
    },
    /// A local filesystem path.
    Path {
        /// The dependency path, relative to the manifest.
        path: PathBuf,
    },
}
