//! A dependency fetched from git.

use serde::{Deserialize, Serialize};

/// A dependency fetched from a git repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct GitDependency {
    /// The repository URL.
    pub git: String,
    /// The branch, tag, or commit to check out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rev: Option<String>,
    /// The linker library name, when the dependency links one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub links: Option<String>,
}
