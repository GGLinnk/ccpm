//! A `[dependencies]` entry and the sources it can name.

mod declaration;
mod default_features;
mod git_dependency;
mod path_dependency;
mod registry_dependency;

pub use declaration::Dependency;
pub use git_dependency::GitDependency;
pub use path_dependency::PathDependency;
pub use registry_dependency::RegistryDependency;
