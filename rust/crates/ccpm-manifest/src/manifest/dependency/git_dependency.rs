//! A dependency fetched from git.

use serde::{Deserialize, Serialize};

use crate::manifest::dependency::default_features::{enabled, is_enabled};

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
    /// Whether the dependency is left out until a feature activates it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
    /// The features asked of the package.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<String>,
    /// Whether the `default` feature of the package is asked of it.
    #[serde(default = "enabled", skip_serializing_if = "is_enabled")]
    pub default_features: bool,
}

impl GitDependency {
    /// The default branch of the repository at `git`, always built, with its default features.
    pub fn new(git: impl Into<String>) -> Self {
        GitDependency {
            git: git.into(),
            rev: None,
            links: None,
            optional: false,
            features: Vec::new(),
            default_features: enabled(),
        }
    }
}
