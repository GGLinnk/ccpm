//! Error type for ccpm-manifest.

use std::path::PathBuf;

use crate::validate::ValidationError;

/// An error produced while reading, parsing, serializing, or validating a manifest or lockfile.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A manifest or lockfile file could not be read from disk.
    #[error("failed to read {path}")]
    Read {
        /// The file that could not be read.
        path: PathBuf,
        /// The underlying filesystem error.
        #[source]
        source: std::io::Error,
    },

    /// A manifest or lockfile file could not be written to disk.
    #[error("failed to write {path}")]
    Write {
        /// The file that could not be written.
        path: PathBuf,
        /// The underlying filesystem error.
        #[source]
        source: std::io::Error,
    },

    /// The text was not valid TOML or did not match the schema.
    #[error("failed to parse TOML")]
    Parse {
        /// The underlying TOML parse error.
        #[source]
        source: toml::de::Error,
    },

    /// The value could not be serialized to TOML.
    #[error("failed to serialize TOML")]
    Serialize {
        /// The underlying TOML serialization error.
        #[source]
        source: toml::ser::Error,
    },

    /// A manifest could not be parsed for a format-preserving edit.
    #[error("failed to edit manifest TOML")]
    Edit {
        /// The underlying TOML edit error.
        #[source]
        source: toml_edit::TomlError,
    },

    /// A parsed manifest violated a schema invariant.
    #[error(transparent)]
    Validation(#[from] ValidationError),

    /// A manifest file violates a schema invariant.
    #[error("{path} is not a valid manifest")]
    InvalidFile {
        /// The manifest that was read.
        path: PathBuf,
        /// The invariant it violates.
        #[source]
        source: ValidationError,
    },
}

/// Result alias for fallible ccpm-manifest operations.
pub type Result<T> = core::result::Result<T, Error>;
