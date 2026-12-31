//! Error type for the ccpm plugin protocol.

/// An error produced while framing or exchanging protocol messages.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The peer closed the stream between two frames.
    #[error("the plugin protocol peer closed the connection")]
    Disconnected,

    /// The stream ended after a frame had started.
    #[error("the plugin protocol stream ended inside a frame")]
    Truncated,

    /// A transport read or write failed.
    #[error("plugin protocol transport failed")]
    Io(#[from] std::io::Error),

    /// A message payload could not be serialized or deserialized.
    #[error("plugin protocol message is not valid JSON")]
    Json(#[from] serde_json::Error),

    /// A framed message exceeded the accepted size limit.
    #[error("plugin protocol message is too large: {len} bytes")]
    MessageTooLarge {
        /// The offending payload length.
        len: usize,
    },

    /// The host and plugin speak incompatible protocol versions.
    #[error(
        "plugin speaks protocol v{plugin}, host speaks v{host}: \
         install ccpm and the plugin from the same release"
    )]
    VersionMismatch {
        /// The protocol version the host speaks.
        host: u32,
        /// The protocol version the plugin speaks.
        plugin: u32,
    },
}

/// Result alias for fallible plugin-protocol operations.
pub type Result<T> = core::result::Result<T, Error>;
