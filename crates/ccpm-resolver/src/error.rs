//! Error type for ccpm-resolver.

use std::path::PathBuf;

/// An error produced while resolving a dependency graph.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A portlib dependency has no matching package in the sync database.
    #[error(
        "portlib dependency {dependency:?} resolves to {package:?}, which is not in the sync database"
    )]
    PortlibNotFound {
        /// The portlib name as written in the manifest.
        dependency: String,
        /// The target-prefixed package name that was looked up.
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

    /// A portlib's required version is not the one the repository offers.
    ///
    /// devkitPro's pacman repository keeps only the current version of a
    /// package and prunes older files, so a requirement the current version
    /// fails cannot be satisfied.
    #[error(
        "{dependency} {requirement} cannot be installed: \
         devkitPro's pacman repository offers only {available} and does not \
         archive older versions"
    )]
    VersionUnavailable {
        /// The portlib name as written in the manifest.
        dependency: String,
        /// The version requirement the manifest declared.
        requirement: String,
        /// The version the repository currently offers.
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
