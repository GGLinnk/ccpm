//! ccpm.toml and ccpm.lock parsing, serialization, and validation.

mod constants;
mod discover;
mod edit;
mod error;
mod feature;
mod inherit;
mod lockfile;
mod manifest;
mod toml_io;
mod validate;

pub use constants::MANIFEST_FILE_NAME;
pub use discover::{find_manifest_upward, manifest_dir, manifests_upward, one_spelling};
pub use edit::{add_dependency, remove_dependency};
pub use error::{Error, Result};
pub use feature::{FeatureTable, FeatureValue};
pub use inherit::{EnclosingWorkspace, InheritanceError};
pub use lockfile::{LOCKFILE_VERSION, LockedPackage, LockedSource, Lockfile};
pub use manifest::{
    Assets, BackendOptions, BackendSelector, BuildConfig, Dependency, GitDependency, Library,
    Manifest, MergeMode, Nacp, Package, PackageKind, PathDependency, ProfileConfig,
    RegistryDependency, TargetConfig, TargetSpec, Targets, Workspace, WorkspacePackage,
};
pub use validate::{FeatureTableError, ValidationError, validate};
