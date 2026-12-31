//! Whether the lockfile may change.

/// What may be done to a lockfile that differs from what a project depends on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockWrite {
    /// It is written.
    Allowed,
    /// It is left as it is, and the difference is an error.
    Refused,
}
