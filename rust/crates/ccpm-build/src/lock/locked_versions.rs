//! What a resolution does with the locked versions.

/// Whether a resolution keeps what the lockfile locks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockedVersions {
    /// Every locked version is kept, as a build does.
    Keep,
    /// Every version moves to what its source offers, as an update does.
    Move,
}
