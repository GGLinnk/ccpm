//! What locking a project gives.

use ccpm_manifest::Lockfile;

/// The result of [`lock_project`](crate::lock_project).
#[derive(Debug, Clone)]
pub struct LockOutcome {
    /// What each build of the request resolves to, in their order.
    pub resolutions: Vec<Lockfile>,
    /// The lockfile of the project.
    pub lockfile: Lockfile,
    /// Whether the file was written, which it is only when what it records differs.
    pub written: bool,
}
