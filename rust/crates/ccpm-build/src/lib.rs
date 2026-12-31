//! Backend-agnostic build-graph orchestration.
//!
//! The orchestrator resolves dependencies, plans the build as a graph of steps, runs it and packages.
//! Steps that do not need each other run in parallel, and up-to-date ones are skipped.
//! Every compile, embed, archive, link and packaging step is delegated to a backend trait object.

mod digest;
mod error;
mod execute;
mod lock;
mod orchestrate;
mod plan;

pub use error::{Error, Result};
pub use lock::{
    LockOutcome, LockRequest, LockTarget, LockWrite, LockedVersions, feature_roots, lock_project,
    read_lockfile, resolve_project,
};
pub use orchestrate::{BuildReport, BuildRequest, BuiltPackage, Replacement, TargetBuild, build};
pub use plan::BuildLayout;
