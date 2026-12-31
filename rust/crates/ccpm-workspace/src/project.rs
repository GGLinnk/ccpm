//! The packages a command operates on: one alone, or the members of a workspace.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ccpm_core::{BackendKind, Profile, Target};
use ccpm_manifest::{
    EnclosingWorkspace, MANIFEST_FILE_NAME, Manifest, ProfileConfig, manifest_dir, manifests_upward,
};

use crate::error::{Error, Result};
use crate::loaded_package::LoadedPackage;
use crate::selected::Selected;
use crate::selection::Selection;
use crate::workspace_root::{WorkspaceRoot, identity};

/// A package on its own, or a workspace and every member of it.
#[derive(Debug, Clone)]
pub struct Project {
    workspace: Option<WorkspaceRoot>,
    /// Never empty outside a workspace.
    members: Vec<LoadedPackage>,
    /// The index of the package enclosing the start directory.
    current: Option<usize>,
}

impl Project {
    /// Discover the project enclosing `start`.
    ///
    /// The nearest `ccpm.toml` at or above `start` belongs to the workspace above it.
    /// A package the workspace does not count among its members stands alone.
    ///
    /// # Errors
    ///
    /// No manifest is found, a manifest cannot be read, or two members declare one name.
    pub fn discover(start: &Path) -> Result<Self> {
        let manifest_path =
            manifests_upward(start)
                .into_iter()
                .next()
                .ok_or_else(|| Error::ManifestNotFound {
                    start: start.to_path_buf(),
                })?;
        let manifest = Manifest::from_path(&manifest_path)?;
        let directory = manifest_dir(&manifest_path);
        let named = manifest
            .package
            .as_ref()
            .and_then(|package| package.workspace.as_deref());
        let Some(enclosing) = EnclosingWorkspace::of(&directory, named)? else {
            return Self::alone(directory, manifest_path, manifest);
        };

        let workspace = WorkspaceRoot::load(&enclosing.root)?;
        let members = load_members(&workspace)?;
        let here = identity(&directory)?;
        let mut current = None;
        for (index, member) in members.iter().enumerate() {
            if identity(member.root())? == here {
                current = Some(index);
            }
        }
        if current.is_none() && here != identity(workspace.root())? {
            tracing::warn!(
                package = %manifest_path.display(),
                workspace = %workspace.manifest_path().display(),
                "no member of the workspace above it, built alone; \
                 name it in `workspace.members` to share the workspace",
            );
            return Self::alone(directory, manifest_path, manifest);
        }
        Ok(Project {
            workspace: Some(workspace),
            members,
            current,
        })
    }

    /// A project of one package.
    fn alone(root: PathBuf, manifest_path: PathBuf, manifest: Manifest) -> Result<Self> {
        let package = LoadedPackage::from_manifest(root, manifest_path, manifest, None)?;
        Ok(Project {
            workspace: None,
            members: vec![package],
            current: Some(0),
        })
    }

    /// The directory holding the lockfile and the `target` directory.
    pub fn root(&self) -> &Path {
        match &self.workspace {
            Some(workspace) => workspace.root(),
            None => self.members[0].root(),
        }
    }

    /// The manifest of [`Project::root`].
    pub fn manifest_path(&self) -> &Path {
        match &self.workspace {
            Some(workspace) => workspace.manifest_path(),
            None => self.members[0].manifest_path(),
        }
    }

    /// The workspace, when the project is one.
    pub fn workspace(&self) -> Option<&WorkspaceRoot> {
        self.workspace.as_ref()
    }

    /// Every package of the project.
    pub fn members(&self) -> &[LoadedPackage] {
        &self.members
    }

    /// Every target and backend the `[targets]` of the packages name.
    ///
    /// Each candidate backend of a target counts, whichever one a command chooses.
    pub fn declared_builds(&self) -> BTreeSet<(Target, BackendKind)> {
        self.members
            .iter()
            .flat_map(|member| member.targets().iter())
            .flat_map(|(target, spec)| {
                spec.backends()
                    .iter()
                    .map(move |backend| (target.clone(), backend.name().clone()))
            })
            .collect()
    }

    /// The package enclosing the start directory, none at the root of a virtual workspace.
    pub fn current(&self) -> Option<&LoadedPackage> {
        self.current.map(|index| &self.members[index])
    }

    /// The configuration of `profile`, that of the root for every package.
    pub fn effective_profile(&self, profile: Profile) -> ProfileConfig {
        match &self.workspace {
            Some(workspace) => workspace.manifest().profile_config(profile),
            None => self.members[0].effective_profile(profile),
        }
    }

    /// The packages `selection` names.
    ///
    /// With nothing selected, a member's directory names that member.
    /// The root names its `default-members`, else its own package, else every member.
    ///
    /// # Errors
    ///
    /// The workspace has no member, a name or a default member is none,
    /// or the selection leaves nothing to operate on.
    pub fn select(&self, selection: &Selection<'_>) -> Result<Selected<'_>> {
        if self.members.is_empty() {
            return Err(Error::NoMembers {
                root: self.root().to_path_buf(),
            });
        }
        let named = !selection.workspace && !selection.packages.is_empty();
        let mut packages: Vec<&LoadedPackage> = if selection.workspace {
            if !selection.packages.is_empty() {
                tracing::warn!(
                    packages = ?selection.packages,
                    "the whole workspace is selected, which the named packages are part of",
                );
            }
            self.members.iter().collect()
        } else if named {
            let mut packages: Vec<&LoadedPackage> = Vec::new();
            for name in selection.packages {
                let member = self.member(name)?;
                if !packages.iter().any(|chosen| chosen.name() == member.name()) {
                    packages.push(member);
                }
            }
            packages
        } else {
            self.unnamed()?
        };
        for name in selection.exclude {
            if self.member(name).is_err() {
                tracing::warn!(package = %name, "excluded, but no member of the workspace");
            }
            packages.retain(|package| package.name() != name);
        }
        if packages.is_empty() {
            return Err(Error::NothingSelected {
                root: self.root().to_path_buf(),
            });
        }
        Ok(Selected { packages, named })
    }

    /// The member declaring `name`.
    fn member(&self, name: &str) -> Result<&LoadedPackage> {
        self.members
            .iter()
            .find(|member| member.name() == name)
            .ok_or_else(|| Error::UnknownPackage {
                name: name.to_owned(),
                members: self
                    .members
                    .iter()
                    .map(|member| member.name().to_owned())
                    .collect(),
            })
    }

    /// The packages operated on when none is selected.
    fn unnamed(&self) -> Result<Vec<&LoadedPackage>> {
        let Some(workspace) = &self.workspace else {
            return Ok(self.members.iter().collect());
        };
        // A member of its own directory, away from the root.
        if let Some(current) = self.current()
            && current.root() != workspace.root()
        {
            return Ok(vec![current]);
        }
        let defaults = workspace.default_member_dirs()?;
        if defaults.is_empty() {
            return Ok(match self.current() {
                Some(root_package) => vec![root_package],
                None => self.members.iter().collect(),
            });
        }
        let mut packages = Vec::new();
        for directory in defaults {
            let wanted = identity(&directory)?;
            let mut found = None;
            for member in &self.members {
                if identity(member.root())? == wanted {
                    found = Some(member);
                }
            }
            packages.push(found.ok_or(Error::DefaultMemberNotAMember {
                directory: directory.clone(),
            })?);
        }
        Ok(packages)
    }
}

/// Load every member of a workspace, one package for each name.
///
/// Names differing only by letter case are one name, as their files are on some file systems.
fn load_members(workspace: &WorkspaceRoot) -> Result<Vec<LoadedPackage>> {
    let mut members = Vec::new();
    let mut declared: BTreeMap<String, (String, PathBuf)> = BTreeMap::new();
    for directory in workspace.member_dirs()? {
        let manifest_path = directory.join(MANIFEST_FILE_NAME);
        let manifest = Manifest::from_path(&manifest_path)?;
        let package = LoadedPackage::from_manifest(
            directory,
            manifest_path,
            manifest,
            Some(workspace.clone()),
        )?;
        match declared.entry(package.name().to_lowercase()) {
            Entry::Vacant(entry) => {
                entry.insert((package.name().to_owned(), package.root().to_path_buf()));
            }
            Entry::Occupied(entry) => {
                let (first_name, first_directory) = entry.get().clone();
                return Err(Error::DuplicateMemberName {
                    first_name,
                    first_directory,
                    second_name: package.name().to_owned(),
                    second_directory: package.root().to_path_buf(),
                });
            }
        }
        if package.root() != workspace.root() && !package.manifest().profile.is_empty() {
            tracing::warn!(
                manifest = %package.manifest_path().display(),
                root = %workspace.manifest_path().display(),
                "the profiles of a member are ignored, those of the workspace root apply",
            );
        }
        members.push(package);
    }
    Ok(members)
}
