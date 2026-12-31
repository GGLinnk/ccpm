//! Error type for ccpm-plugin.

use std::path::PathBuf;

/// An error produced while managing the plugin store.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The user home directory could not be determined.
    #[error("could not determine the home directory for the plugin store")]
    NoHomeDir,

    /// A filesystem operation on a store path failed.
    #[error("{operation} {path}")]
    Io {
        /// The operation that was being attempted.
        operation: &'static str,
        /// The path the operation acted on.
        path: PathBuf,
        /// The underlying I/O cause.
        #[source]
        source: std::io::Error,
    },

    /// A `plugin.toml` manifest could not be parsed.
    #[error("invalid plugin manifest {path}")]
    Manifest {
        /// The manifest that failed to parse.
        path: PathBuf,
        /// The underlying parse cause.
        #[source]
        source: toml::de::Error,
    },

    /// A directory offered as a plugin has no `plugin.toml`.
    #[error("{path} is not a plugin directory: no plugin.toml")]
    NotAPlugin {
        /// The directory that was inspected.
        path: PathBuf,
    },

    /// The named plugin is not present in the store.
    #[error("plugin {name:?} is not installed")]
    NotInstalled {
        /// The plugin name that was looked up.
        name: String,
    },

    /// A plugin with the same name is already installed in the store.
    #[error("plugin {name:?} is already installed")]
    AlreadyInstalled {
        /// The plugin name that collided.
        name: String,
    },

    /// A plugin process could not be started.
    #[error("could not start plugin {executable}")]
    Spawn {
        /// The plugin executable that failed to start.
        executable: PathBuf,
        /// The underlying spawn failure.
        #[source]
        source: std::io::Error,
    },

    /// A host/plugin protocol exchange failed.
    #[error("plugin protocol exchange failed")]
    Protocol(#[from] ccpm_plugin_protocol::Error),

    /// The toolchain query of a new connection got no answer.
    #[error("querying the plugin's toolchain failed")]
    ToolchainQuery {
        /// The failed exchange.
        #[source]
        source: ccpm_backend::Error,
    },

    /// A panic left an exchange unfinished, so what the plugin sends next is unknown.
    #[error("an earlier request was cut short, so the plugin connection is unusable")]
    ConnectionAbandoned,

    /// A plugin's opening handshake was invalid or incomplete.
    #[error("plugin handshake failed: {reason}")]
    Handshake {
        /// What made the handshake invalid.
        reason: String,
    },
}

/// Result alias for fallible ccpm-plugin operations.
pub type Result<T> = core::result::Result<T, Error>;
