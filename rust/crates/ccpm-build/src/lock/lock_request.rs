//! What locking a project is asked to do.

use ccpm_workspace::Project;

use crate::lock::{LockTarget, LockWrite, LockedVersions};

/// The inputs of [`lock_project`](crate::lock_project).
pub struct LockRequest<'a> {
    /// The project, whose root holds the lockfile.
    pub project: &'a Project,
    /// The builds resolved against their package sources.
    pub targets: &'a [LockTarget<'a>],
    /// What the resolution does with the locked versions.
    pub versions: LockedVersions,
    /// Whether the lockfile may change.
    pub write: LockWrite,
}
