//! The one lockfile of a project: what it records, and when it changes.

mod constants;
mod feature_roots;
mod lock_outcome;
mod lock_request;
mod lock_target;
mod lock_write;
mod locked_versions;
mod merge;
mod project_graph;
mod project_lock;
mod retention;
mod stored;

pub use feature_roots::feature_roots;
pub use lock_outcome::LockOutcome;
pub use lock_request::LockRequest;
pub use lock_target::LockTarget;
pub use lock_write::LockWrite;
pub use locked_versions::LockedVersions;
pub use project_graph::resolve_project;
pub use project_lock::lock_project;
pub use stored::read_lockfile;
