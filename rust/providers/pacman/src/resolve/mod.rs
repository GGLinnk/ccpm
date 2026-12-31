//! Expanding a request into a dependency-ordered set of packages.

mod request;
mod resolution_plan;
mod resolved_package;
mod resolver;

pub use request::ResolveRequest;
pub use resolution_plan::ResolutionPlan;
pub use resolved_package::ResolvedPackage;
pub(crate) use resolver::{exact, resolve};
