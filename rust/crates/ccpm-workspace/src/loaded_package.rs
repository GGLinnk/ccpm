//! A loaded package together with its workspace context.

use std::path::{Path, PathBuf};

use ccpm_core::{BackendKind, Profile, Target};
use ccpm_manifest::{Manifest, Package, ProfileConfig, Targets};

use crate::error::{Error, Result};
use crate::project::Project;
use crate::workspace_root::WorkspaceRoot;

/// A ccpm package loaded from disk together with its workspace context.
#[derive(Debug, Clone)]
pub struct LoadedPackage {
    root: PathBuf,
    manifest_path: PathBuf,
    manifest: Manifest,
    package: Package,
    workspace: Option<WorkspaceRoot>,
}

impl LoadedPackage {
    /// Discover and load the package enclosing `start`.
    ///
    /// # Errors
    ///
    /// No manifest is at or above `start`, or the one found is a workspace root without a package.
    /// Otherwise the failures of [`Project::discover`].
    pub fn discover(start: &Path) -> Result<Self> {
        let project = Project::discover(start)?;
        match project.current() {
            Some(package) => Ok(package.clone()),
            None => Err(Error::NotAPackage {
                manifest_path: project.manifest_path().to_path_buf(),
            }),
        }
    }

    /// The package the manifest at `manifest_path` declares, in the directory `root`.
    ///
    /// # Errors
    ///
    /// [`Error::NotAPackage`] when the manifest has no `[package]`.
    pub(crate) fn from_manifest(
        root: PathBuf,
        manifest_path: PathBuf,
        manifest: Manifest,
        workspace: Option<WorkspaceRoot>,
    ) -> Result<Self> {
        let Some(package) = manifest.package.clone() else {
            return Err(Error::NotAPackage { manifest_path });
        };
        Ok(LoadedPackage {
            root,
            manifest_path,
            manifest,
            package,
            workspace,
        })
    }

    /// The package root directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The path to the package `ccpm.toml`.
    pub fn manifest_path(&self) -> &Path {
        &self.manifest_path
    }

    /// The parsed package manifest.
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// The `[package]` table.
    pub fn package(&self) -> &Package {
        &self.package
    }

    /// The package name.
    pub fn name(&self) -> &str {
        &self.package.name
    }

    /// The enclosing workspace, when the package belongs to one.
    pub fn workspace(&self) -> Option<&WorkspaceRoot> {
        self.workspace.as_ref()
    }

    /// The `[targets]` that apply to this package.
    ///
    /// The member's own `[targets]` win.
    /// A member that declares none holds the workspace `[workspace.targets]`.
    pub fn targets(&self) -> &Targets {
        &self.manifest.targets
    }

    /// The target built when none is named on the command line.
    pub fn default_target(&self) -> Option<&Target> {
        self.targets().default_target()
    }

    /// The backend that builds `target`, honoring an explicit `override_name`.
    ///
    /// Returns `None` when the target is not declared, or when the override
    /// names a backend the target does not list.
    pub fn backend_for(
        &self,
        target: &Target,
        override_name: Option<&BackendKind>,
    ) -> Option<BackendKind> {
        self.targets()
            .get(target)
            .and_then(|spec| spec.select_backend(override_name))
            .cloned()
    }

    /// The configuration of `profile`.
    ///
    /// It is that of the workspace root for a member, and the package's own otherwise.
    pub fn effective_profile(&self, profile: Profile) -> ProfileConfig {
        self.workspace
            .as_ref()
            .map_or(&self.manifest, WorkspaceRoot::manifest)
            .profile_config(profile)
    }
}
