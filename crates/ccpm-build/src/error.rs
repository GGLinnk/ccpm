//! Error type for ccpm-build.

use std::path::PathBuf;

/// An error produced while orchestrating a build.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// `ccpm build` was run against a manifest that declares no application.
    #[error("manifest at {manifest_path} does not declare an application package")]
    NotAnApplication {
        /// The manifest that lacked an `[package]` with `kind = "app"`.
        manifest_path: PathBuf,
    },

    /// A declared source or data directory does not exist.
    #[error("build input directory {path} does not exist")]
    MissingInputDir {
        /// The directory that was expected.
        path: PathBuf,
    },

    /// A library dependency declares no `[package]`, so it has no name under
    /// which to build a static archive.
    #[error("library dependency at {path} declares no [package] section")]
    DependencyNotAPackage {
        /// The dependency directory that lacked a `[package]`.
        path: PathBuf,
    },

    /// A filesystem operation failed.
    #[error("filesystem operation on {path} failed")]
    Io {
        /// The path the operation targeted.
        path: PathBuf,
        /// The underlying filesystem error.
        #[source]
        source: std::io::Error,
    },

    /// Dependency resolution failed.
    #[error(transparent)]
    Resolve(#[from] ccpm_resolver::Error),

    /// A manifest could not be read, parsed, or validated.
    #[error(transparent)]
    Manifest(#[from] ccpm_manifest::Error),

    /// A backend capability operation failed.
    #[error(transparent)]
    Backend(#[from] ccpm_backend::Error),
}

/// Result alias for fallible ccpm-build operations.
pub type Result<T> = core::result::Result<T, Error>;
