//! A loaded workspace root.

use std::path::{Path, PathBuf};

use ccpm_manifest::Manifest;

use crate::discover::{self, MANIFEST_FILE_NAME};
use crate::error::{Error, Result};

/// A workspace-root `ccpm.toml` loaded from disk.
#[derive(Debug, Clone)]
pub struct WorkspaceRoot {
    root: PathBuf,
    manifest_path: PathBuf,
    manifest: Manifest,
}

impl WorkspaceRoot {
    /// Build a workspace root from an already-parsed manifest.
    pub(crate) fn from_loaded(manifest_path: PathBuf, manifest: Manifest) -> Self {
        WorkspaceRoot {
            root: discover::manifest_dir(&manifest_path),
            manifest_path,
            manifest,
        }
    }

    /// The workspace root directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The path to the workspace-root `ccpm.toml`.
    pub fn manifest_path(&self) -> &Path {
        &self.manifest_path
    }

    /// The parsed workspace-root manifest.
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// Member package directories declared in `[workspace.members]`,
    /// resolved against the workspace root.
    pub fn member_dirs(&self) -> Vec<PathBuf> {
        self.manifest
            .workspace
            .as_ref()
            .map(|workspace| {
                workspace
                    .members
                    .iter()
                    .map(|member| self.root.join(member))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The manifest path of each declared member.
    ///
    /// Errors when a declared member directory has no `ccpm.toml`.
    pub fn member_manifest_paths(&self) -> Result<Vec<PathBuf>> {
        let mut paths = Vec::new();
        for dir in self.member_dirs() {
            let manifest = dir.join(MANIFEST_FILE_NAME);
            if !manifest.is_file() {
                return Err(Error::MemberManifestMissing { member: dir });
            }
            paths.push(manifest);
        }
        Ok(paths)
    }
}
