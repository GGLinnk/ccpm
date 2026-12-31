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

    /// The work of a request panicked.
    #[error("the work of the request did not finish")]
    Task(#[source] tokio::task::JoinError),

    /// The body of a publish could not be held on disk.
    #[error("holding the publish body on disk")]
    Upload(#[source] std::io::Error),

    /// A mirror run failed while talking to the devkitPro repository.
    #[error("mirroring the devkitPro repository failed")]
    Pacman(#[from] ccpm_pacman::Error),
}

/// Result alias for fallible registry-storage operations.
pub type Result<T> = core::result::Result<T, Error>;
