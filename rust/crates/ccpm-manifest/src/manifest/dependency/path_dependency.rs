//! A dependency at a local path.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// A dependency at a local filesystem path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct PathDependency {
    /// The path to the dependency, relative to the manifest.
    pub path: PathBuf,
    /// The linker library name, when the dependency links one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub links: Option<String>,
}
