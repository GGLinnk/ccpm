//! Error type for the ccpkg server.

use std::path::PathBuf;

/// An error produced while operating the registry storage.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A filesystem operation on a registry path failed.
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

    /// A package's index file held a record that could not be (de)serialized.
    #[error("the index of {name} is malformed")]
    Index {
        /// The package whose index failed.
        name: String,
        /// The underlying JSON cause.
        #[source]
        source: serde_json::Error,
    },

    /// The thread refreshing the mirror could not be started.
    #[error("starting the mirror worker")]
    MirrorWorker(#[source] std::io::Error),

    /// A response could not be written as JSON.
    #[error("serializing a response")]
    Serialize(#[source] serde_json::Error),

    /// Binding the HTTP listener to its address failed.
    #[error("binding the server to {addr}")]
    Bind {
        /// The address the server tried to bind.
        addr: String,
        /// The underlying bind failure.
        #[source]
        source: Box<dyn std::error::Error + Send + Sync + 'static>,
    },

    /// A mirror run failed while talking to the devkitPro repository.
    #[error("mirroring the devkitPro repository failed")]
    Pacman(#[from] ccpm_pacman::Error),

    /// A mirrored archive did not hash to the checksum the database listed.
    #[error(
        "checksum mismatch for {package} {version}: the database lists {expected}, the download hashes to {computed}"
    )]
    ChecksumMismatch {
        /// The package whose archive mismatched.
        package: String,
        /// The version whose archive mismatched.
        version: String,
        /// The checksum the database advertised.
        expected: String,
        /// The checksum the downloaded archive hashed to.
        computed: String,
    },
}

/// Result alias for fallible registry-storage operations.
pub type Result<T> = core::result::Result<T, Error>;
