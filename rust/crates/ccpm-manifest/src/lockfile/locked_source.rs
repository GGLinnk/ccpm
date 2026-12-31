//! The origin of a locked package.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// The origin a locked package was resolved from.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LockedSource {
    /// A package resolved through a provider/registry.
    Registry {
        /// The full package name as resolved from the registry.
        registry: String,
    },
    /// A git repository.
    Git {
        /// The repository URL.
        git: String,
        /// The branch, tag or commit the manifest asks for, `HEAD` when it names none.
        rev: String,
        /// The commit `rev` resolved to, absent while nothing has fetched it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        commit: Option<String>,
    },
    /// A local filesystem path.
    Path {
        /// The dependency path, relative to the manifest.
        path: PathBuf,
    },
}
