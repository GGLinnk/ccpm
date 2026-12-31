//! Error type for ccpm-workspace.

use std::path::PathBuf;

/// An error produced while discovering or loading a workspace or package.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// No `ccpm.toml` was found at the start directory or any parent.
    #[error("no ccpm.toml found in {start} or any parent directory")]
    ManifestNotFound {
        /// The directory the upward search started from.
        start: PathBuf,
    },

    /// The discovered manifest describes no package.
    #[error("manifest {manifest_path} declares no [package] section")]
    NotAPackage {
        /// The manifest that lacked a `[package]` section.
        manifest_path: PathBuf,
    },

    /// A directory listed in `[workspace.members]` has no manifest.
    #[error("workspace member directory {member} has no ccpm.toml")]
    MemberManifestMissing {
        /// The member directory missing a `ccpm.toml`.
        member: PathBuf,
    },

    /// A manifest could not be read, parsed, or validated.
    #[error(transparent)]
    Manifest(#[from] ccpm_manifest::Error),
}

/// Result alias for fallible ccpm-workspace operations.
pub type Result<T> = core::result::Result<T, Error>;
