//! The lockfile file of a project.

use ccpm_manifest::Lockfile;
use ccpm_workspace::Project;

use crate::error::{Error, Result};
use crate::lock::constants::LOCKFILE_NAME;

/// Write the lockfile of a project at its root.
///
/// # Errors
///
/// The file cannot be written.
pub fn write_lockfile(project: &Project, lockfile: &Lockfile) -> Result<()> {
    lockfile
        .write_to_path(project.root().join(LOCKFILE_NAME))
        .map_err(Error::from)
}
