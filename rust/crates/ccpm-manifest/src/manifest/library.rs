//! The `[lib]` table.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::manifest::merge_mode::MergeMode;

/// Source and header layout of a library package.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Library {
    /// Directories scanned for the library's compilable sources.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<PathBuf>,
    /// Directories exported to consumers as include paths.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub includes: Vec<PathBuf>,
    /// How the library is combined into a consumer.
    #[serde(default)]
    pub merge: MergeMode,
}
