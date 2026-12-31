//! The workspace a manifest belongs to.

use std::path::{Path, PathBuf};

use crate::constants::MANIFEST_FILE_NAME;
use crate::discover::{manifest_dir, manifests_upward, one_spelling};
use crate::error::{Error, Result};
use crate::inherit::InheritanceError;
use crate::manifest::Workspace;
use crate::toml_io;

/// The workspace root above a manifest, with its `[workspace]` table.
#[derive(Debug, Clone)]
pub struct EnclosingWorkspace {
    /// The workspace root directory.
    pub root: PathBuf,
    /// The manifest of the workspace root.
    pub manifest_path: PathBuf,
    /// Its `[workspace]` table.
    pub workspace: Workspace,
}

impl EnclosingWorkspace {
    /// The workspace of the manifest in `directory`.
    ///
    /// `named` is the `package.workspace` directory of that manifest, when it sets one.
    /// Otherwise the nearest manifest at or above `directory` declaring `[workspace]` is the root.
    /// A root excluding `directory` is passed over.
    ///
    /// # Errors
    ///
    /// A manifest on the way cannot be read, or `named` is no workspace root.
    pub fn of(directory: &Path, named: Option<&Path>) -> Result<Option<Self>> {
        let directory = one_spelling(directory).map_err(|source| InheritanceError::Directory {
            path: directory.to_path_buf(),
            source,
        })?;
        if let Some(named) = named {
            return Self::named_by(&directory, named).map(Some);
        }
        for manifest_path in manifests_upward(&directory) {
            if let Some(found) = Self::declared_by(&manifest_path)?
                && !found.workspace.excludes(&found.root, &directory)
            {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// The workspace at `named`, the `package.workspace` of the manifest in `directory`.
    fn named_by(directory: &Path, named: &Path) -> Result<Self> {
        let manifest = directory.join(MANIFEST_FILE_NAME);
        let missing = || InheritanceError::NamedWorkspaceMissing {
            manifest: manifest.clone(),
            named: directory.join(named),
        };
        let root = one_spelling(&directory.join(named)).map_err(|_| missing())?;
        let root_manifest = root.join(MANIFEST_FILE_NAME);
        if !root_manifest.is_file() {
            return Err(missing().into());
        }
        Self::declared_by(&root_manifest)?.ok_or_else(|| {
            InheritanceError::NotAWorkspace {
                manifest: manifest.clone(),
                named: root,
            }
            .into()
        })
    }

    /// The workspace a manifest declares, if it declares one.
    fn declared_by(manifest_path: &Path) -> Result<Option<Self>> {
        if !manifest_path.is_file() {
            return Ok(None);
        }
        let mut table: toml::Table = toml_io::read_manifest_file(manifest_path)?;
        let Some(workspace) = table.remove("workspace") else {
            return Ok(None);
        };
        let workspace = workspace.try_into().map_err(|source| Error::ParseFile {
            path: manifest_path.to_path_buf(),
            source: Box::new(source),
        })?;
        Ok(Some(EnclosingWorkspace {
            root: manifest_dir(manifest_path),
            manifest_path: manifest_path.to_path_buf(),
            workspace,
        }))
    }
}
