//! The `[workspace]` table.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::manifest::dependency::Dependency;
use crate::manifest::targets::Targets;
use crate::manifest::workspace_package::WorkspacePackage;

/// The `[workspace]` table at a workspace-root manifest.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Workspace {
    /// Member package directories, relative to the workspace root, each a path or a glob pattern.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<PathBuf>,
    /// Directories below the root that are no members, unless `members` names them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude: Vec<PathBuf>,
    /// The members built from the root when none is selected, each a path or a glob pattern.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub default_members: Vec<PathBuf>,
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

impl Workspace {
    /// Whether `directory` is excluded from the workspace rooted at `root`.
    ///
    /// An entry of `members` naming a directory above `directory` wins over `exclude`.
    pub fn excludes(&self, root: &Path, directory: &Path) -> bool {
        let below = |entry: &PathBuf| directory.starts_with(root.join(entry));
        self.exclude.iter().any(below) && !self.members.iter().any(below)
    }
}
