//! The `[workspace]` table.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::manifest::dependency::Dependency;
use crate::manifest::targets::Targets;
use crate::manifest::workspace_package::WorkspacePackage;

/// The `[workspace]` table at a workspace-root manifest.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Workspace {
    /// Member package directories, relative to the workspace root.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<PathBuf>,
    /// Package fields shared by every member.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<WorkspacePackage>,
    /// Dependencies shared by every member.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dependencies: BTreeMap<String, Dependency>,
    /// Targets shared by every member that declares none of its own.
    #[serde(default, skip_serializing_if = "Targets::is_empty")]
    pub targets: Targets,
}
