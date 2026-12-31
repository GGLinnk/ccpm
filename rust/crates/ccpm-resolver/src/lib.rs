//! Dependency graph resolution into the ccpm.lock lockfile.

mod error;
mod resolve;

pub use error::{Error, LockedPackageUnavailable, Result, StatedRequirement};
pub use resolve::{pinned, resolve, resolve_from_lock};
