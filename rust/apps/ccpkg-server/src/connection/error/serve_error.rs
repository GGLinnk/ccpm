//! Why the server could not serve.

use std::io;

/// A failure to start serving.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ServeError {
    /// The address could not be bound.
    #[error("binding the server to {address}")]
    Bind {
        /// The address the server tried to bind.
        address: String,
        /// The underlying bind failure.
        #[source]
        source: io::Error,
    },

    /// The runtime serving the connections could not be started.
    #[error("starting the runtime")]
    Runtime(#[source] io::Error),

    /// The bound socket could not be handed to the runtime.
    #[error("listening on the bound address")]
    Listen(#[source] io::Error),

    /// The request to stop cannot be listened for.
    #[error("listening for the request to stop")]
    Signal(#[source] io::Error),
}
