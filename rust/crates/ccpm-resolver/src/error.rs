//! Error type for ccpm-resolver.

use std::path::PathBuf;

/// An error produced while resolving a dependency graph.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A registry dependency names a package the backend cannot find.
    #[error("package {package:?} was not found by the package backend")]
    PackageNotFound {
        /// The full package name that was looked up.
        package: String,
    },

    /// A path dependency does not point at a package manifest.
    #[error("path dependency {dependency:?} at {manifest_path} declares no [package] section")]
    PathDependencyNotAPackage {
        /// The dependency key as written in the manifest.
        dependency: String,
        /// The manifest that lacked a `[package]` section.
        manifest_path: PathBuf,
    },

    /// The dependency graph contains a cycle.
    #[error("dependency cycle through package {package:?}")]
    DependencyCycle {
        /// A package on the cycle.
        package: String,
    },

    /// A version requirement in the manifest could not be parsed.
    #[error("dependency {dependency:?} has an invalid version requirement")]
    InvalidVersionRequirement {
        /// The dependency the requirement was declared on.
        dependency: String,
        /// The underlying requirement parse failure.
        #[source]
        source: ccpm_core::Error,
    },

    /// A dependency's required version is not the one the source offers.
    ///
    /// The package backend reports a single available version; a source that
    /// retains only the current version cannot satisfy a requirement that
    /// version fails.
    #[error(
        "{dependency} {requirement} cannot be satisfied: \
         the package source offers only {available}"
    )]
    VersionUnavailable {
        /// The full package name.
        dependency: String,
        /// The version requirement the manifest declared.
        requirement: String,
        /// The version the source currently offers.
        available: String,
    },

    /// A dependency manifest could not be read, parsed, or validated.
    #[error(transparent)]
    Manifest(#[from] ccpm_manifest::Error),

    /// The package backend failed while resolving portlib metadata.
    #[error(transparent)]
    Backend(#[from] ccpm_backend::Error),
}

/// Result alias for fallible ccpm-resolver operations.
pub type Result<T> = core::result::Result<T, Error>;
