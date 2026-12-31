//! Dependency graph resolution into the ccpm.lock lockfile.

mod error;
mod resolve;

pub use error::{Error, Result, StatedRequirement};
pub use resolve::resolve;
