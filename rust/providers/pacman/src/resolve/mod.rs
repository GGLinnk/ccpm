//! Expanding a request into a dependency-ordered set of packages.

mod request;
mod resolved;
mod resolver;

pub use request::ResolveRequest;
pub use resolved::{ResolutionPlan, ResolvedPackage};
pub(crate) use resolver::resolve;
