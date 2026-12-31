//! The structured error a plugin reports for a failed operation.

use std::fmt;

use ccpm_core::Target;
use serde::{Deserialize, Serialize};

/// An error a plugin returns when a requested operation fails.
///
/// The variants mirror the `ccpm-backend` error cases that carry information
/// the host acts on, so a failure crosses the wire faithfully instead of
/// being flattened to a bare string.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum RemoteError {
    /// The plugin has no toolchain installed.
    ToolchainNotInstalled,
    /// The plugin does not build for the requested target.
    TargetUnsupported {
        /// The requested target.
        target: Target,
        /// The targets the plugin builds for.
        provided: Vec<Target>,
    },
    /// Required packages are not installed.
    MissingPackages {
        /// The packages that are missing.
        packages: Vec<String>,
        /// The command that installs them.
        install_command: String,
    },
    /// An external tool exited unsuccessfully.
    ToolFailed {
        /// The tool that was invoked.
        tool: String,
        /// The process exit code, absent when the process was signalled.
        exit_code: Option<i32>,
        /// The captured standard error output.
        stderr: String,
    },
    /// Any other failure, carrying a human-readable message.
    Failed {
        /// A description of the failure.
        message: String,
    },
}

impl RemoteError {
    /// Build a generic failure from a message.
    pub fn failed(message: impl Into<String>) -> Self {
        RemoteError::Failed {
            message: message.into(),
        }
    }
}

impl fmt::Display for RemoteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RemoteError::ToolchainNotInstalled => f.write_str("the toolchain is not installed"),
            RemoteError::TargetUnsupported { target, .. } => {
                write!(f, "the {target} target is not provided")
            }
            RemoteError::MissingPackages { packages, .. } => write!(
                f,
                "required packages are not installed: {}",
                packages.join(", "),
            ),
            RemoteError::ToolFailed { tool, .. } => write!(f, "external tool {tool} failed"),
            RemoteError::Failed { message } => f.write_str(message),
        }
    }
}

impl std::error::Error for RemoteError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{read_message, write_message};

    #[test]
    fn a_missing_toolchain_survives_a_frame_round_trip() {
        let mut buffer = Vec::new();
        write_message(&mut buffer, &RemoteError::ToolchainNotInstalled).unwrap();

        let mut cursor = buffer.as_slice();
        let read: RemoteError = read_message(&mut cursor).unwrap();
        assert_eq!(read, RemoteError::ToolchainNotInstalled);
    }

    #[test]
    fn missing_packages_survives_a_frame_round_trip() {
        let error = RemoteError::MissingPackages {
            packages: vec!["switch-deko3d".to_owned()],
            install_command: "dkp-pacman -S switch-deko3d".to_owned(),
        };
        let mut buffer = Vec::new();
        write_message(&mut buffer, &error).unwrap();

        let mut cursor = buffer.as_slice();
        let read: RemoteError = read_message(&mut cursor).unwrap();
        assert_eq!(read, error);
    }

    #[test]
    fn tool_failure_keeps_its_captured_stderr() {
        let error = RemoteError::ToolFailed {
            tool: "aarch64-none-elf-g++".to_owned(),
            exit_code: Some(1),
            stderr: "error: expected ';'".to_owned(),
        };
        let mut buffer = Vec::new();
        write_message(&mut buffer, &error).unwrap();

        let mut cursor = buffer.as_slice();
        let read: RemoteError = read_message(&mut cursor).unwrap();
        assert_eq!(read, error);
    }
}
