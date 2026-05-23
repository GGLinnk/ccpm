//! The `[workspace.package]` table.

use ccpm_core::Version;
use serde::{Deserialize, Serialize};

/// Package fields shared by every member of a workspace.
///
/// The build layer applies these as defaults for members that do not set
/// the corresponding field themselves.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspacePackage {
    /// Shared package version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<Version>,
    /// Shared author list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub authors: Vec<String>,
    /// Shared package description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}
