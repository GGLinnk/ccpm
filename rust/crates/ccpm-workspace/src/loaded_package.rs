//! A loaded package together with its workspace context.

use std::path::{Path, PathBuf};

use ccpm_core::{BackendKind, Profile, Target};
use ccpm_manifest::{Manifest, ProfileConfig, Targets};

use crate::discover;
use crate::error::{Error, Result};
use crate::workspace_root::WorkspaceRoot;

/// A ccpm package loaded from disk together with its workspace context.
#[derive(Debug, Clone)]
pub struct LoadedPackage {
    root: PathBuf,
    manifest_path: PathBuf,
    manifest: Manifest,
    workspace: Option<WorkspaceRoot>,
}

impl LoadedPackage {
    /// Discover and load the package enclosing `start`.
    ///
    /// Walks upward from `start` for the nearest `ccpm.toml`, then continues
    /// upward for a manifest that declares `[workspace]`.
    pub fn discover(start: &Path) -> Result<Self> {
        let manifests = discover::manifests_upward(start);
        let manifest_path = manifests
            .first()
            .cloned()
            .ok_or_else(|| Error::ManifestNotFound {
                start: start.to_path_buf(),
            })?;

        let manifest = Manifest::from_path(&manifest_path)?;
        if manifest.package.is_none() {
            return Err(Error::NotAPackage { manifest_path });
        }

        let workspace = discover_workspace(&manifests, &manifest_path, &manifest)?;
        let root = discover::manifest_dir(&manifest_path);

        Ok(LoadedPackage {
            root,
            manifest_path,
            manifest,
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

    /// The enclosing workspace, when the package belongs to one.
    pub fn workspace(&self) -> Option<&WorkspaceRoot> {
        self.workspace.as_ref()
    }

    /// The `[targets]` that apply to this package.
    ///
    /// The member's own `[targets]` win; a member that declares none inherits
    /// the workspace `[workspace.targets]`.
    pub fn targets(&self) -> &Targets {
        if !self.manifest.targets.is_empty() {
            return &self.manifest.targets;
        }
        if let Some(workspace) = &self.workspace
            && let Some(section) = &workspace.manifest().workspace
            && !section.targets.is_empty()
        {
            return &section.targets;
        }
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

    /// The configuration for `profile`, merging the workspace layer beneath
    /// the member layer field by field.
    pub fn effective_profile(&self, profile: Profile) -> ProfileConfig {
        let workspace_layer = self
            .workspace
            .as_ref()
            .and_then(|workspace| workspace.manifest().profile.get(&profile))
            .cloned()
            .unwrap_or_default();
        let member_layer = self
            .manifest
            .profile
            .get(&profile)
            .cloned()
            .unwrap_or_default();
        merge_profile(workspace_layer, member_layer)
    }
}

/// Find the workspace a package belongs to among the manifests above it.
fn discover_workspace(
    manifests: &[PathBuf],
    package_manifest_path: &Path,
    package_manifest: &Manifest,
) -> Result<Option<WorkspaceRoot>> {
    for path in manifests {
        if path == package_manifest_path {
            if package_manifest.workspace.is_some() {
                return Ok(Some(WorkspaceRoot::from_loaded(
                    path.clone(),
                    package_manifest.clone(),
                )));
            }
            continue;
        }
        let manifest = Manifest::from_path(path)?;
        if manifest.workspace.is_some() {
            return Ok(Some(WorkspaceRoot::from_loaded(path.clone(), manifest)));
        }
    }
    Ok(None)
}

/// Overlay `over` onto `base`, taking each set field from `over`.
fn merge_profile(base: ProfileConfig, over: ProfileConfig) -> ProfileConfig {
    ProfileConfig {
        opt_level: over.opt_level.or(base.opt_level),
        debug: over.debug.or(base.debug),
        strip: over.strip.or(base.strip),
        lto: over.lto.or(base.lto),
    }
}
