//! A loaded workspace root and its members.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use ccpm_manifest::{Dependency, MANIFEST_FILE_NAME, Manifest, one_spelling};

use crate::error::{Error, Result};
use crate::member_pattern::directories_of;

/// A workspace-root `ccpm.toml` loaded from disk.
#[derive(Debug, Clone)]
pub struct WorkspaceRoot {
    root: PathBuf,
    manifest_path: PathBuf,
    manifest: Manifest,
}

/// The member directories found so far, each once whatever its spelling.
#[derive(Default)]
struct Members {
    directories: Vec<PathBuf>,
    identities: BTreeSet<PathBuf>,
}

impl WorkspaceRoot {
    /// Load the workspace root in the directory `root`.
    pub(crate) fn load(root: &Path) -> Result<Self> {
        let root = spelled(root)?;
        let manifest_path = root.join(MANIFEST_FILE_NAME);
        let manifest = Manifest::from_path(&manifest_path)?;
        warn_about_ignored_tables(&manifest_path, &manifest);
        Ok(WorkspaceRoot {
            root,
            manifest_path,
            manifest,
        })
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

    /// The directory of every member, in the order of their paths.
    ///
    /// - The root, when it declares a package.
    /// - Each directory `members` names.
    /// - Each path dependency of a member that lies below the root.
    ///
    /// A directory `exclude` names is no member.
    ///
    /// # Errors
    ///
    /// A directory `members` names has no manifest, or a member's manifest cannot be read.
    pub fn member_dirs(&self) -> Result<Vec<PathBuf>> {
        let mut members = Members::default();
        if self.manifest.package.is_some() {
            members.add(self.root.clone())?;
        }
        let Some(workspace) = &self.manifest.workspace else {
            return Ok(members.directories);
        };
        for entry in &workspace.members {
            for directory in directories_of(&self.root, entry)? {
                if workspace.excludes(&self.root, &directory) {
                    continue;
                }
                if !directory.join(MANIFEST_FILE_NAME).is_file() {
                    return Err(Error::MemberManifestMissing { member: directory });
                }
                members.add(spelled(&directory)?)?;
            }
        }

        // The list grows as it is read, which follows the dependencies transitively.
        let mut read = 0;
        while let Some(directory) = members.directories.get(read).cloned() {
            read += 1;
            let manifest = Manifest::from_path(directory.join(MANIFEST_FILE_NAME))?;
            for dependency in declared_paths(&manifest) {
                let declared = directory.join(dependency);
                // A dependency that names no package is reported where it is resolved.
                if !declared.join(MANIFEST_FILE_NAME).is_file() {
                    continue;
                }
                let declared = spelled(&declared)?;
                if declared.starts_with(&self.root) && !workspace.excludes(&self.root, &declared) {
                    members.add(declared)?;
                }
            }
        }
        members.directories.sort();
        Ok(members.directories)
    }

    /// The manifest path of each member.
    ///
    /// # Errors
    ///
    /// As [`WorkspaceRoot::member_dirs`].
    pub fn member_manifest_paths(&self) -> Result<Vec<PathBuf>> {
        Ok(self
            .member_dirs()?
            .into_iter()
            .map(|directory| directory.join(MANIFEST_FILE_NAME))
            .collect())
    }

    /// The directories `default-members` names, none when it is not declared.
    ///
    /// # Errors
    ///
    /// An entry cannot be read as a path or a pattern.
    pub(crate) fn default_member_dirs(&self) -> Result<Vec<PathBuf>> {
        let mut directories = Vec::new();
        let entries = self
            .manifest
            .workspace
            .iter()
            .flat_map(|workspace| &workspace.default_members);
        for entry in entries {
            directories.extend(directories_of(&self.root, entry)?);
        }
        Ok(directories)
    }
}

impl Members {
    /// Add a member directory, unless another spelling of it is one already.
    fn add(&mut self, directory: PathBuf) -> Result<()> {
        if self.identities.insert(identity(&directory)?) {
            self.directories.push(directory);
        }
        Ok(())
    }
}

/// Say which tables of a virtual root have no effect, a root building no package.
fn warn_about_ignored_tables(manifest_path: &Path, manifest: &Manifest) {
    if manifest.package.is_some() {
        return;
    }
    let ignored: Vec<&str> = [
        ("[dependencies]", !manifest.dependencies.is_empty()),
        ("[targets]", !manifest.targets.is_empty()),
        ("[features]", !manifest.features.is_empty()),
        ("[lib]", manifest.lib.is_some()),
    ]
    .into_iter()
    .filter_map(|(table, declared)| declared.then_some(table))
    .collect();
    if !ignored.is_empty() {
        tracing::warn!(
            manifest = %manifest_path.display(),
            tables = %ignored.join(", "),
            "ignored in a virtual workspace root; \
             see [workspace.dependencies] and [workspace.targets]",
        );
    }
}

/// The paths every dependency table of a manifest names, whatever its target.
fn declared_paths(manifest: &Manifest) -> impl Iterator<Item = &Path> {
    let overlays = manifest
        .targets
        .iter()
        .filter_map(|(_, spec)| spec.dependencies())
        .flat_map(|table| table.values());
    manifest
        .dependencies
        .values()
        .chain(overlays)
        .filter_map(|dependency| match dependency {
            Dependency::Path(path) => Some(path.path.as_path()),
            Dependency::Version(_) | Dependency::Git(_) | Dependency::Registry(_) => None,
        })
}

/// The one spelling of an existing directory.
pub(crate) fn spelled(directory: &Path) -> Result<PathBuf> {
    one_spelling(directory).map_err(|source| Error::Directory {
        path: directory.to_path_buf(),
        source,
    })
}

/// What two spellings of one directory have in common.
pub(crate) fn identity(directory: &Path) -> Result<PathBuf> {
    fs::canonicalize(directory).map_err(|source| Error::Directory {
        path: directory.to_path_buf(),
        source,
    })
}
