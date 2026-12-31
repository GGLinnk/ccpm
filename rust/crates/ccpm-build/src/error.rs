//! Error type for ccpm-build.

use std::path::PathBuf;

use ccpm_core::error_chain;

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

    /// A library dependency declares no `[package]`, so it has no name to be built under.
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

    /// One source file failed to compile.
    #[error("{source_file} failed to compile")]
    UnitFailed {
        /// The source file of the unit.
        source_file: PathBuf,
        /// What the compile failed on.
        #[source]
        cause: Box<Error>,
    },

    /// Several source files failed to compile.
    #[error("{} source files failed to compile:{}", .failures.len(), listed(.failures))]
    UnitsFailed {
        /// One failure for each source file.
        failures: Vec<Error>,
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

/// Fail with every unit that did not compile, if any.
pub(crate) fn reject_failed_units(mut failures: Vec<Error>) -> Result<()> {
    if failures.len() > 1 {
        return Err(Error::UnitsFailed { failures });
    }
    failures.pop().map_or(Ok(()), Err)
}

/// One line for each failure, with the chain of its causes.
fn listed(failures: &[Error]) -> String {
    failures
        .iter()
        .map(|failure| format!("\n{}", error_chain(failure)))
        .collect()
}
