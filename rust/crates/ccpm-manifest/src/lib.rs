//! ccpm.toml and ccpm.lock parsing, serialization, and validation.

mod edit;
mod error;
mod lockfile;
mod manifest;
mod toml_io;
mod validate;

pub use edit::{add_dependency, remove_dependency};
pub use error::{Error, Result};
pub use lockfile::{LOCKFILE_VERSION, LockedPackage, LockedSource, Lockfile};
pub use manifest::{
    Assets, BackendOptions, BackendSelector, BuildConfig, Dependency, GitDependency, Library,
    Manifest, MergeMode, Nacp, Package, PackageKind, PathDependency, ProfileConfig,
    RegistryDependency, TargetConfig, TargetSpec, Targets, Workspace, WorkspacePackage,
};
pub use validate::{ValidationError, validate};
