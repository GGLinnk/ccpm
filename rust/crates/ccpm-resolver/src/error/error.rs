//! Error type for ccpm-resolver.

use std::path::PathBuf;

use crate::error::locked_package_unavailable::LockedPackageUnavailable;
use crate::error::stated_requirement::StatedRequirement;
use crate::features::ActivationError;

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

    /// Two path directories declare one package name, whatever its letter case.
    #[error(
        "{first_directory} declares package {first_name:?} and \
         {second_directory} declares {second_name:?}: one name takes one directory"
    )]
    PackageNameCollision {
        /// The name the first directory declares.
        first_name: String,
        /// The directory read first.
        first_directory: PathBuf,
        /// The name the second directory declares.
        second_name: String,
        /// The directory read second.
        second_directory: PathBuf,
    },

    /// A path dependency's directory could not be identified.
    #[error("failed to identify the dependency directory {path}")]
    Directory {
        /// The directory.
        path: PathBuf,
        /// The underlying filesystem error.
        #[source]
        source: std::io::Error,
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

    /// The version the source offers does not meet every requirement on a package.
    ///
    /// The package backend reports a single available version.
    /// A source retaining only that version cannot satisfy a requirement it fails.
    #[error(
        "{dependency} cannot satisfy {}: the package source offers only {available}",
        listed(.requirements)
    )]
    VersionUnavailable {
        /// The full package name.
        dependency: String,
        /// Every requirement stated on the package, at least one of them unmet.
        requirements: Vec<StatedRequirement>,
        /// The version the source currently offers.
        available: String,
    },

    /// Packages the lockfile records are neither installed nor served as recorded.
    #[error(
        "neither an installed copy nor the package source gives what ccpm.lock holds:{}",
        lines(.packages)
    )]
    LockedPackagesUnavailable {
        /// Each package and why, in order of name.
        packages: Vec<LockedPackageUnavailable>,
    },

    /// A dependency manifest could not be read, parsed, or validated.
    #[error(transparent)]
    Manifest(#[from] ccpm_manifest::Error),

    /// The features asked for cannot be activated.
    #[error(transparent)]
    Activation(#[from] ActivationError),

    /// The package backend failed while resolving portlib metadata.
    #[error(transparent)]
    Backend(#[from] ccpm_backend::Error),
}

/// `requirements` in the words of one sentence.
fn listed(requirements: &[StatedRequirement]) -> String {
    let requirements: Vec<String> = requirements.iter().map(ToString::to_string).collect();
    requirements.join(" and ")
}

/// One line for each package that cannot be given as recorded.
fn lines(packages: &[LockedPackageUnavailable]) -> String {
    packages
        .iter()
        .map(|package| format!("\n{package}"))
        .collect()
}

/// Result alias for fallible ccpm-resolver operations.
pub type Result<T> = core::result::Result<T, Error>;
