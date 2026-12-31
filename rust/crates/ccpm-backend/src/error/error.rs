//! Error type shared by every backend capability.

use ccpm_core::BackendKind;

/// An error produced by a backend capability operation.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The backend does not implement the requested capability.
    #[error("the {backend} backend does not support {capability}")]
    BackendUnsupported {
        /// The backend that lacks the capability.
        backend: BackendKind,
        /// The capability operation that was requested.
        capability: &'static str,
    },

    /// The backend has no toolchain installed.
    #[error("the toolchain is not installed")]
    ToolchainNotInstalled,

    /// One or more required packages are not installed.
    #[error("required packages are not installed")]
    MissingPackages {
        /// The packages that are missing.
        packages: Vec<String>,
        /// The command that installs them.
        install_command: String,
    },

    /// An external tool exited unsuccessfully.
    #[error("external tool {tool} failed{}\n{stderr}", exit_status(*exit_code))]
    ToolFailed {
        /// The tool that was invoked.
        tool: String,
        /// The process exit code, absent when the process was signalled.
        exit_code: Option<i32>,
        /// The captured standard error output.
        stderr: String,
    },

    /// A plugin reported a failure for a requested operation.
    #[error("plugin reported: {message}")]
    Plugin {
        /// The failure message the plugin returned.
        message: String,
    },

    /// An IO or underlying-subsystem failure occurred during a backend
    /// operation.
    #[error("backend operation failed")]
    Io {
        /// The underlying error.
        #[source]
        source: Box<dyn std::error::Error + Send + Sync + 'static>,
    },
}

/// Render a process exit code as a trailing clause for an error message.
fn exit_status(exit_code: Option<i32>) -> String {
    match exit_code {
        Some(code) => format!(" with exit code {code}"),
        None => String::new(),
    }
}

/// Result alias for fallible backend operations.
pub type Result<T> = core::result::Result<T, Error>;
