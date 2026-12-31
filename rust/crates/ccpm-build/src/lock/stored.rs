//! The lockfile file of a project.

use std::io::ErrorKind;

use ccpm_manifest::Lockfile;
use ccpm_workspace::Project;

use crate::error::{Error, Result};
use crate::lock::constants::LOCKFILE_NAME;

/// The lockfile at the root of a project, none when the project has none yet.
///
/// # Errors
///
/// [`Error::UnreadableLockfile`] when the file is there and cannot be read as a lockfile.
pub fn read_lockfile(project: &Project) -> Result<Option<Lockfile>> {
    match Lockfile::from_path(project.root().join(LOCKFILE_NAME)) {
        Ok(lockfile) => Ok(Some(lockfile)),
        Err(ccpm_manifest::Error::Read { source, .. }) if source.kind() == ErrorKind::NotFound => {
            Ok(None)
        }
        Err(source) => Err(Error::UnreadableLockfile { source }),
    }
}

/// Write the lockfile of a project at its root.
pub(super) fn write_lockfile(project: &Project, lockfile: &Lockfile) -> Result<()> {
    lockfile
        .write_to_path(project.root().join(LOCKFILE_NAME))
        .map_err(Error::from)
}
