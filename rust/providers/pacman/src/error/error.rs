//! Error type for the pacman provider.

use std::path::PathBuf;

use ccpm_http::HttpError;

use crate::decompress::DecompressError;

/// An error produced while operating a pacman repository client.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A repository was constructed with a non-HTTPS base URL.
    #[error("the base URL {url:?} is not HTTPS")]
    RepositoryNotHttps {
        /// The rejected base URL.
        url: String,
    },

    /// A repository was constructed with an empty name.
    #[error("the repository name is empty")]
    RepositoryNameEmpty,

    /// An install was requested with no repositories configured.
    #[error("no repositories are configured")]
    NoRepositoriesConfigured,

    /// An HTTP request failed.
    #[error(transparent)]
    Http(#[from] HttpError),

    /// A filesystem operation failed.
    #[error("{operation} {path}")]
    Io {
        /// The operation that was attempted.
        operation: &'static str,
        /// The path the operation acted on.
        path: PathBuf,
        /// The underlying I/O cause.
        #[source]
        source: std::io::Error,
    },

    /// A repository database could not be decompressed.
    #[error("decompressing the {repository} repository database failed")]
    DatabaseDecompress {
        /// The repository whose database failed to decompress.
        repository: String,
        /// The underlying cause.
        #[source]
        source: DecompressError,
    },

    /// A repository database archive could not be walked.
    #[error("reading the {repository} repository database failed")]
    Database {
        /// The repository whose database failed to read.
        repository: String,
        /// The underlying archive cause.
        #[source]
        source: std::io::Error,
    },

    /// A package descriptor in a repository database is missing a field.
    #[error("a descriptor in the {repository} repository database is missing the %{field}% field")]
    Desc {
        /// The repository the descriptor came from.
        repository: String,
        /// The required `desc` field that was absent.
        field: &'static str,
    },

    /// A downloaded package did not match its recorded checksum.
    #[error("checksum mismatch for {package}: expected {expected}, computed {computed}")]
    ChecksumMismatch {
        /// The package whose checksum did not match.
        package: String,
        /// The checksum recorded in the repository database.
        expected: String,
        /// The checksum computed over the downloaded bytes.
        computed: String,
    },

    /// A package archive could not be decompressed.
    #[error("decompressing {package} failed")]
    PackageDecompress {
        /// The package that failed to decompress.
        package: String,
        /// The underlying cause.
        #[source]
        source: DecompressError,
    },

    /// A package archive could not be extracted.
    #[error("extracting {package} failed")]
    Extract {
        /// The package that failed to extract.
        package: String,
        /// The underlying archive cause.
        #[source]
        source: std::io::Error,
    },

    /// A requested name matched neither a package nor a group.
    #[error("unknown package or group {name:?}")]
    UnknownName {
        /// The name that could not be resolved.
        name: String,
    },

    /// The install ledger could not be read or written.
    #[error("{operation} the install ledger {path}")]
    Ledger {
        /// The operation that was attempted.
        operation: &'static str,
        /// The ledger path.
        path: PathBuf,
        /// The underlying I/O or serialization cause.
        #[source]
        source: std::io::Error,
    },
}

/// Result alias for fallible pacman-provider operations.
pub type Result<T> = core::result::Result<T, Error>;
