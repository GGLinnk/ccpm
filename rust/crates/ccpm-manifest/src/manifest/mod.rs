//! The `ccpm.toml` manifest schema.

mod assets;
mod build_config;
mod dependency;
mod kind;
mod library;
mod merge_mode;
mod nacp;
mod package;
mod profile_config;
mod schema;
mod targets;
mod workspace;
mod workspace_package;

pub use assets::Assets;
pub use build_config::BuildConfig;
pub use dependency::{Dependency, GitDependency, PathDependency, RegistryDependency};
pub use kind::PackageKind;
pub use library::Library;
pub use merge_mode::MergeMode;
pub use nacp::Nacp;
pub use package::Package;
pub use profile_config::ProfileConfig;
pub use schema::Manifest;
pub use targets::{BackendOptions, BackendSelector, TargetConfig, TargetSpec, Targets};
pub use workspace::Workspace;
pub use workspace_package::WorkspacePackage;
